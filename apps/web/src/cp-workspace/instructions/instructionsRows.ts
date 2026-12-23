/**
 * The plan as the dialog's rows: one per step the Diagram shows
 * (`instructionSteps`), numbered as the Diagram numbers them, each with a
 * title for what kind of step it is, the sentence the plan can say for it, its
 * accuracy label, and how much of it the engine proved. A crease made in
 * several stretches is one row, and its sentences name earlier creases by
 * these rows' numbers.
 *
 * **No fold-direction word is made here.** A valley or mountain move is titled
 * "Fold": which way a crease goes is the Fold workspace's to say, from the fold
 * it landed, and not this module's to read off the plan's request.
 *
 * Pure: a `t` and a plan in, plain rows out.
 */
import type { TFunction } from 'i18next';
import { creasingSentence } from './draftText';
import { collapseWords, orderWords } from './instructionsWords';
import { creaseNumbering, instructionSteps } from './instructionSteps';
import type {
  CreasingPlan,
  CreasingStep,
  KnownBase,
  MoveFamily,
  Plan,
  Proof,
  Step,
} from './planTypes';
import { howLabel, howSentence, partName, type CreaseNumbering } from './stepWording';

export interface InstructionsRow {
  /** The step's number, from 1; null for a turn-over, which the Diagram does not number. */
  readonly number: number | null;
  readonly title: string;
  /** The sentences the plan says for the step; empty when it has none (a fold by eye, a collapse). */
  readonly sentence: string;
  /** "Approximate: about 3.2% …" or "By eye"; null for a step found exactly. */
  readonly label: string | null;
  readonly proof: Proof;
  /** How much the engine proved, in words. */
  readonly proofWords: string;
}

export function baseName(t: TFunction, base: KnownBase): string {
  switch (base) {
    case 'kite':
      return t('dialogs:instructions.base.kite', 'kite base');
    case 'blintz':
      return t('dialogs:instructions.base.blintz', 'blintz base');
    case 'preliminary':
      return t('dialogs:instructions.base.preliminary', 'preliminary base');
    case 'waterbomb':
      return t('dialogs:instructions.base.waterbomb', 'waterbomb base');
    case 'fish':
      return t('dialogs:instructions.base.fish', 'fish base');
    case 'bird':
      return t('dialogs:instructions.base.bird', 'bird base');
    case 'frog':
      return t('dialogs:instructions.base.frog', 'frog base');
  }
}

export function moveTitle(t: TFunction, family: MoveFamily): string {
  switch (family) {
    case 'valley':
    case 'mountain':
      return t('dialogs:instructions.move.fold', 'Fold');
    case 'inside_reverse':
      return t('dialogs:instructions.move.insideReverse', 'Inside reverse fold');
    case 'outside_reverse':
      return t('dialogs:instructions.move.outsideReverse', 'Outside reverse fold');
    case 'petal':
      return t('dialogs:instructions.move.petal', 'Petal fold');
    case 'squash':
      return t('dialogs:instructions.move.squash', 'Squash fold');
    case 'rabbit_ear':
      return t('dialogs:instructions.move.rabbitEar', 'Rabbit ear');
    case 'swivel':
      return t('dialogs:instructions.move.swivel', 'Swivel fold');
    case 'crimp':
      return t('dialogs:instructions.move.crimp', 'Crimp');
    case 'tuck':
      return t('dialogs:instructions.move.tuck', 'Tuck');
    case 'open_sink':
      return t('dialogs:instructions.move.openSink', 'Open sink');
    case 'closed_sink':
      return t('dialogs:instructions.move.closedSink', 'Closed sink');
  }
}

function stepTitle(t: TFunction, step: Step): string {
  switch (step.kind.kind) {
    case 'precrease':
      return t('dialogs:instructions.step.precrease', 'Make a crease');
    case 'base':
      return t('dialogs:instructions.step.base', 'Fold the {{base}}', {
        base: baseName(t, step.kind.base),
      });
    case 'guided_collapse':
      return t('dialogs:instructions.step.collapse', 'Collapse the creased paper');
    case 'move':
      return moveTitle(t, step.kind.family);
    case 'turn_over':
      return t('dialogs:instructions.step.turnOver', 'Turn the paper over');
    case 'repeat':
      return t('dialogs:instructions.step.repeat', 'Repeat the move ({{count}} copies)', {
        count: step.kind.copies,
      });
  }
}

export function proofWords(t: TFunction, proof: Proof): string {
  switch (proof) {
    case 'replayed':
      return t('dialogs:instructions.proof.replayed', 'Proved by replay');
    case 'guidance':
      return t(
        'dialogs:instructions.proof.guidance',
        'Guidance: only the start and end are proved'
      );
    case 'judgement':
      return t('dialogs:instructions.proof.judgement', 'Judged by eye, not proved');
  }
}

/** What the plan says of where a step works: a construction, the line already on the paper, or the collapse's creases. */
function rowSentence(t: TFunction, step: Step, numberOf: CreaseNumbering): string {
  if (step.kind.kind === 'guided_collapse') return collapseWords(t, step.op) ?? '';
  const found = step.locating;
  if (!found) return '';
  if (found.by === 'existing') {
    return t('dialogs:instructions.step.along', 'Along {{part}}.', {
      part: partName(found.part, numberOf),
    });
  }
  return howSentence(found.how, numberOf) ?? '';
}

function creaseRow(
  t: TFunction,
  plan: Pick<Plan, 'steps'>,
  creasing: CreasingPlan,
  step: CreasingStep,
  number: number,
  planSteps: readonly number[],
  numberOf: CreaseNumbering
): InstructionsRow {
  const proof: Proof =
    planSteps.length > 0
      ? plan.steps[planSteps[0]!]!.proof
      : howLabel(step.how) === null
        ? 'replayed'
        : 'judgement';
  return {
    number,
    title:
      step.made.kind === 'pinches'
        ? t('dialogs:instructions.step.pinch', 'Make a pinch')
        : t('dialogs:instructions.step.precrease', 'Make a crease'),
    sentence:
      creasingSentence(creasing, step, numberOf) ??
      t(
        'dialogs:instructions.step.byEye',
        'Fold by eye along the line this step’s picture in the Diagram shows.'
      ),
    label: howLabel(step.how),
    proof,
    proofWords: proofWords(t, proof),
  };
}

export function instructionsRows(
  t: TFunction,
  plan: Pick<Plan, 'steps' | 'creasing'>
): InstructionsRow[] {
  const numberOf = creaseNumbering(plan.creasing?.steps ?? []);
  return instructionSteps(plan).map((step) => {
    if (step.kind === 'crease') {
      return creaseRow(
        t,
        plan,
        plan.creasing!,
        step.creasing,
        step.number,
        step.planSteps,
        numberOf
      );
    }
    const planStep = plan.steps[step.planStep]!;
    if (step.kind === 'order') {
      const order = planStep.kind.kind === 'guided_collapse' ? planStep.kind.order : null;
      return {
        number: step.number,
        title: t('dialogs:instructions.step.order', 'Work through the collapse in this order'),
        sentence: order ? orderWords(t, order, plan.creasing?.sheet ?? null) : '',
        label: null,
        proof: planStep.proof,
        proofWords: proofWords(t, planStep.proof),
      };
    }
    return {
      number: step.number,
      title: stepTitle(t, planStep),
      sentence: rowSentence(t, planStep, numberOf),
      label: planStep.label,
      proof: planStep.proof,
      proofWords: proofWords(t, planStep.proof),
    };
  });
}
