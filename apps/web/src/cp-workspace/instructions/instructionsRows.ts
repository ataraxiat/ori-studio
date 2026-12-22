/**
 * The plan as the dialog's rows: one per step, each with a title for what kind
 * of step it is, the sentence the plan can say for it, its accuracy label, and
 * how much of it the engine proved.
 *
 * **No fold-direction word is made here.** A valley or mountain move is titled
 * "Fold": which way a crease goes is the Fold workspace's to say, from the fold
 * it landed, and not this module's to read off the plan's request.
 *
 * Pure: a `t` and a plan in, plain rows out.
 */
import type { TFunction } from 'i18next';
import type { KnownBase, MoveFamily, Plan, Proof, Step } from './planTypes';
import { howSentence, partName } from './stepWording';

export interface InstructionsRow {
  /** The step's number, from 1. */
  readonly number: number;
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

/** What the plan says of where a step works: a construction, or the line already on the paper. */
function rowSentence(t: TFunction, step: Step): string {
  const found = step.locating;
  if (!found) return '';
  if (found.by === 'existing') {
    return t('dialogs:instructions.step.along', 'Along {{part}}.', { part: partName(found.part) });
  }
  return howSentence(found.how) ?? '';
}

export function instructionsRows(t: TFunction, plan: Pick<Plan, 'steps'>): InstructionsRow[] {
  return plan.steps.map((step, i) => ({
    number: i + 1,
    title: stepTitle(t, step),
    sentence: rowSentence(t, step),
    label: step.label,
    proof: step.proof,
    proofWords: proofWords(t, step.proof),
  }));
}
