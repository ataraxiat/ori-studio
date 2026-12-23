/**
 * The three outputs a record builds: References cards, a Fold sequence, and a
 * Diagram. Each adds new documents or new steps and never deletes or replaces
 * what the owner already has: the Fold sequence goes in beside the owner's
 * sequences, and Diagram steps are added after the diagram's last.
 *
 * - **Cards** are the creasing plan's, through the existing References pull.
 * - **The Fold sequence** is the Fold draft, installed whole or not at all.
 * - **The Diagram** is the cards first and then the Fold steps, in plan order,
 *   through the existing pulls, and last the finished model, front and back.
 *   A guided collapse is followed by the card that numbers its areas in the
 *   order to work them (`collapseOrderCard`). The Fold steps
 *   skip the precreases when the cards already show them. Each step's text
 *   comes from `planStepText`, the one writer of a labelled step's words, so a
 *   label reaches the page. The steps go after the owner's own, so a sentence
 *   that names a crease by its step names it by the number the Diagram gives
 *   that step (`creaseNumbering`).
 *
 * What touches the store and the Fold session is behind `OutputDeps`, so the
 * assembly is tested without either.
 */
import type { TFunction } from 'i18next';
import type { DiagramFoldMoment, SentDiagramEntry } from '../../diagram/document/diagramDocument';
import type { HeldFoldSequence } from '../../fold/document/foldSequenceFile';
import type { ReferencesDiagramCard } from '../references/referencesDiagramCards';
import { collapseOrderCard } from './collapseOrderCard';
import { creasingCards } from './creasingCards';
import { draftText, planStepText } from './draftText';
import { foldSequenceOfDraft } from './foldSequenceOfDraft';
import { creaseNumbering, planStepNumber } from './instructionSteps';
import type { BuiltOutput, InstructionsRecord } from './instructionsRecord';
import { collapseWords, finishedBackWords, finishedWords } from './instructionsWords';
import type { CreaseNumbering } from './stepWording';

/** One Fold step to capture for the Diagram, at a moment, and the plan step it carries out. */
export interface FoldStepRequest {
  readonly foldStepId: string;
  readonly planStep: number;
  /** `after` is the state the step leaves: the finished model, after the last. */
  readonly moment: DiagramFoldMoment;
  /** The side of the paper the picture shows. */
  readonly side: 'front' | 'back';
}

export interface CapturedFoldStep {
  readonly planStep: number;
  readonly entry: SentDiagramEntry;
}

export interface OutputDeps {
  readonly t: TFunction;
  /** How many numbered steps the Diagram has before anything is added. */
  readonly diagramStepCount: () => number;
  /** Add a sequence beside the owner's, shown first. Its id, or null when it could not be added. */
  readonly appendFoldSequence: (sequence: HeldFoldSequence) => string | null;
  /** The id of the Fold sequence on screen. */
  readonly shownFoldSequenceId: () => string | null;
  /** The steps of Fold sequence `sequenceId`, in order. */
  readonly foldStepIds: (sequenceId: string) => readonly string[];
  /** Add cards at the diagram's end, as one undo step. */
  readonly pullCards: (cards: readonly ReferencesDiagramCard[]) => Promise<'pulled' | 'refused'>;
  /** Capture steps of the shown Fold sequence from its replay, in order; null when the capture failed. */
  readonly captureFoldSteps: (
    sequenceId: string,
    requests: readonly FoldStepRequest[]
  ) => Promise<readonly CapturedFoldStep[] | null>;
  /** Add captured steps at the diagram's end, as one undo step. */
  readonly pullFoldEntries: (entries: readonly SentDiagramEntry[]) => Promise<'pulled' | 'refused'>;
  readonly foldTitle: string;
  readonly now: () => number;
}

export type OutputRefusal =
  | 'no-plan'
  | 'no-cards'
  | 'fold-draft-refused'
  | 'fold-draft-unreadable'
  | 'fold-sequence-not-added'
  | 'cards-refused'
  | 'capture-failed'
  | 'diagram-refused';

export type OutputResult =
  /** `outputs` is what was made: a Diagram that had to install the Fold sequence first says both. */
  | { readonly status: 'built'; readonly outputs: readonly BuiltOutput[] }
  /** `step` is the refused step's number as the dialog shows it, when it has one. */
  | { readonly status: 'refused'; readonly reason: OutputRefusal; readonly step?: number };

function hasSteps(record: InstructionsRecord): boolean {
  return record.plan.status !== 'failed' && record.plan.steps.length > 0;
}

/** How a Diagram whose first new step is numbered `first` names the step that made a crease. */
function diagramNumbering(record: InstructionsRecord, first: number): CreaseNumbering {
  return creaseNumbering(record.plan.creasing?.steps ?? [], first);
}

/**
 * The cards the creasing plan makes, for a Diagram whose first new step is
 * numbered `first`: none for a plan without precreases.
 */
export function cardsOf(
  record: InstructionsRecord,
  first: number
): readonly ReferencesDiagramCard[] {
  const cards = creasingCards(record.plan, diagramNumbering(record, first));
  return cards.status === 'ok' ? cards.cards : [];
}

export async function buildCards(
  record: InstructionsRecord,
  deps: OutputDeps
): Promise<OutputResult> {
  if (!hasSteps(record)) return { status: 'refused', reason: 'no-plan' };
  const cards = cardsOf(record, deps.diagramStepCount() + 1);
  if (cards.length === 0) return { status: 'refused', reason: 'no-cards' };
  if ((await deps.pullCards(cards)) === 'refused') {
    return { status: 'refused', reason: 'cards-refused' };
  }
  return { status: 'built', outputs: [{ kind: 'cards', at: deps.now() }] };
}

export function buildFoldSequence(record: InstructionsRecord, deps: OutputDeps): OutputResult {
  if (!hasSteps(record)) return { status: 'refused', reason: 'no-plan' };
  if ('refused' in record.foldDraft) {
    const step = planStepNumber(record.plan, record.foldDraft.refused.step);
    return { status: 'refused', reason: 'fold-draft-refused', ...(step ? { step } : {}) };
  }
  const made = foldSequenceOfDraft(record.foldDraft, deps.foldTitle);
  if (made.status === 'unreadable') {
    const step = planStepNumber(record.plan, made.step);
    return { status: 'refused', reason: 'fold-draft-unreadable', ...(step ? { step } : {}) };
  }
  const sequenceId = deps.appendFoldSequence(made.sequence);
  if (sequenceId === null) return { status: 'refused', reason: 'fold-sequence-not-added' };
  return {
    status: 'built',
    outputs: [{ kind: 'fold-sequence', sequenceId, at: deps.now() }],
  };
}

/** The sequence this record's Fold sequence output made, when it is still the one on screen. */
function shownSequenceOf(record: InstructionsRecord, deps: OutputDeps): string | null {
  const shown = deps.shownFoldSequenceId();
  const made = record.built.some(
    (output) => output.kind === 'fold-sequence' && output.sequenceId === shown
  );
  return made ? shown : null;
}

/**
 * The Fold steps the diagram takes from the draft: all of them, or those the
 * cards do not already show, then the state the last leaves, the finished
 * model, from the front and from the back.
 */
function foldRequests(
  record: InstructionsRecord,
  stepIds: readonly string[],
  cardsShown: boolean
): FoldStepRequest[] {
  if ('refused' in record.foldDraft) return [];
  const drafts = record.foldDraft.steps;
  const steps = drafts.flatMap((draft, i): FoldStepRequest[] => {
    const planStep = record.plan.steps[draft.planStep]!;
    if (cardsShown && planStep.kind.kind === 'precrease') return [];
    return [{ foldStepId: stepIds[i]!, planStep: draft.planStep, moment: 'before', side: 'front' }];
  });
  const last = drafts.length - 1;
  if (last < 0 || stepIds[last] === undefined) return steps;
  const finished = (side: FoldStepRequest['side']): FoldStepRequest => ({
    foldStepId: stepIds[last]!,
    planStep: drafts[last]!.planStep,
    moment: 'after',
    side,
  });
  return [...steps, finished('front'), finished('back')];
}

/** A captured Fold step's text: Fold's words for it, the collapse's own words, and the plan's label. */
function foldEntryText(
  record: InstructionsRecord,
  request: Pick<FoldStepRequest, 'planStep' | 'moment' | 'side'>,
  said: string,
  numberOf: CreaseNumbering,
  t: TFunction
): string {
  if (request.moment === 'after') {
    const sentence = request.side === 'back' ? finishedBackWords(t) : finishedWords(t);
    return draftText({ sentence, label: null });
  }
  const step = record.plan.steps[request.planStep]!;
  const collapse = step.kind.kind === 'guided_collapse' ? collapseWords(t, step.op) : null;
  return planStepText(step, numberOf, collapse ? `${said} ${collapse}` : said);
}

/**
 * The card that numbers a guided collapse's areas, and the place in
 * `requests` of the Fold step it follows; none when the plan has no collapse
 * with a working order in the requests.
 */
function orderCardAfter(
  record: InstructionsRecord,
  requests: readonly FoldStepRequest[],
  t: TFunction
): { readonly card: ReferencesDiagramCard; readonly after: number } | null {
  const kindOf = (request: FoldStepRequest) => record.plan.steps[request.planStep]!.kind;
  const after = requests.findIndex(
    (request) => request.moment === 'before' && kindOf(request).kind === 'guided_collapse'
  );
  const kind = after < 0 ? null : kindOf(requests[after]!);
  if (kind?.kind !== 'guided_collapse' || kind.order === null) return null;
  const card = collapseOrderCard(t, record.plan.creasing, kind.order);
  return card ? { card, after } : null;
}

export async function buildDiagram(
  record: InstructionsRecord,
  deps: OutputDeps
): Promise<OutputResult> {
  const made: BuiltOutput[] = [];
  let sequenceId = shownSequenceOf(record, deps);
  if (sequenceId === null) {
    const built = buildFoldSequence(record, deps);
    if (built.status === 'refused') return built;
    made.push(...built.outputs);
    sequenceId = built.outputs[0]!.sequenceId!;
  }
  const first = deps.diagramStepCount() + 1;
  const numberOf = diagramNumbering(record, first);
  const cards = cardsOf(record, first);
  if (cards.length > 0 && (await deps.pullCards(cards)) === 'refused') {
    return { status: 'refused', reason: 'cards-refused' };
  }
  const requests = foldRequests(record, deps.foldStepIds(sequenceId), cards.length > 0);
  if (requests.length > 0) {
    const captured = await deps.captureFoldSteps(sequenceId, requests);
    if (captured === null || captured.length !== requests.length) {
      return { status: 'refused', reason: 'capture-failed' };
    }
    const entries = captured.map(({ entry }, i): SentDiagramEntry =>
      'kind' in entry
        ? entry
        : { ...entry, text: foldEntryText(record, requests[i]!, entry.text, numberOf, deps.t) }
    );
    const order = orderCardAfter(record, requests, deps.t);
    const split = order ? order.after + 1 : 0;
    const runs = order ? [entries.slice(0, split), entries.slice(split)] : [entries];
    for (const [i, run] of runs.entries()) {
      if (i === 1 && order && (await deps.pullCards([order.card])) === 'refused') {
        return { status: 'refused', reason: 'cards-refused' };
      }
      if (run.length > 0 && (await deps.pullFoldEntries(run)) === 'refused') {
        return { status: 'refused', reason: 'diagram-refused' };
      }
    }
  }
  return {
    status: 'built',
    outputs: [...made, { kind: 'diagram', sequenceId, at: deps.now() }],
  };
}
