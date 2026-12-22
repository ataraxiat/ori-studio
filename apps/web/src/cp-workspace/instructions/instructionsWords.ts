/**
 * The dialog's sentences: what each plan status, stage, stop reason and
 * refusal is called. Pure: a `t` and a value in, text out, so the wording is
 * read and tested apart from the layout.
 *
 * The step sentences are not here: they come from the sequencer's own words in
 * English (`stepWording.ts`). Everything the dialog says around them is
 * translated.
 */
import type { TFunction } from 'i18next';
import type { OutputRefusal } from './buildInstructionsOutputs';
import type { RunRefusal, VerbRefusal } from './instructionsDialogStore';
import type { BuiltOutputKind } from './instructionsRecord';
import type { InstructionsStage } from './runInstructions';
import type { Plan, PlanStatus, StopReason } from './planTypes';

export function statusTitle(t: TFunction, status: PlanStatus): string {
  switch (status) {
    case 'move_by_move':
      return t('dialogs:instructions.status.moveByMove', 'Move by move');
    case 'collapse_then_moves':
      return t('dialogs:instructions.status.collapseThenMoves', 'Collapse, then moves');
    case 'collapse_only':
      return t('dialogs:instructions.status.collapseOnly', 'Collapse only');
    case 'failed':
      return t('dialogs:instructions.status.failed', 'Failed');
  }
}

export function statusMeaning(t: TFunction, status: PlanStatus): string {
  switch (status) {
    case 'move_by_move':
      return t(
        'dialogs:instructions.status.moveByMoveMeaning',
        'Every fold is a proven move or a known base.'
      );
    case 'collapse_then_moves':
      return t(
        'dialogs:instructions.status.collapseThenMovesMeaning',
        'A collapse that is guidance only, then folds that are proven move by move.'
      );
    case 'collapse_only':
      return t(
        'dialogs:instructions.status.collapseOnlyMeaning',
        'A collapse that is guidance only reaches the finished form. Only its start and end are proved.'
      );
    case 'failed':
      return t(
        'dialogs:instructions.status.failedMeaning',
        'No instructions could be made for this crease pattern.'
      );
  }
}

export function stopReasonWords(t: TFunction, reason: StopReason): string {
  switch (reason) {
    case 'complete':
      return t(
        'dialogs:instructions.stop.complete',
        'The search reached a flat sheet or a known base.'
      );
    case 'exhausted':
      return t('dialogs:instructions.stop.exhausted', 'The search ran out of moves to try.');
    case 'state_limit':
      return t('dialogs:instructions.stop.stateLimit', 'The search reached its limit on states.');
    case 'time_limit':
      return t('dialogs:instructions.stop.timeLimit', 'The search reached its time limit.');
    case 'no_finished_form':
      return t('dialogs:instructions.stop.noFinishedForm', 'The engine found no finished form.');
    case 'final_proof_failed':
      return t(
        'dialogs:instructions.stop.finalProofFailed',
        'The final check of the whole sequence failed.'
      );
    case 'stopped':
      return t(
        'dialogs:instructions.stop.stopped',
        'The search was stopped, and the plan is made from what it found.'
      );
  }
}

/** The summary: how the creases were explained, and the final proof. */
export function summaryWords(t: TFunction, plan: Pick<Plan, 'summary'>): string[] {
  const { summary } = plan;
  const lines = [
    t('dialogs:instructions.summary.creases', {
      count: summary.folded_creases,
      defaultValue_one: '1 crease in the finished form.',
      defaultValue_other: '{{count}} creases in the finished form.',
    }),
    t(
      'dialogs:instructions.summary.explained',
      '{{moves}} by named moves, {{bases}} by known bases, {{collapse}} by guided collapse.',
      { moves: summary.by_moves, bases: summary.by_bases, collapse: summary.by_collapse }
    ),
    summary.final_proof === 'passed'
      ? t(
          'dialogs:instructions.summary.proofPassed',
          'The whole sequence was replayed from a blank sheet and reached the finished form.'
        )
      : summary.final_proof === 'failed'
        ? t(
            'dialogs:instructions.summary.proofFailed',
            'The whole sequence was replayed from a blank sheet and did not reach the finished form.'
          )
        : t('dialogs:instructions.summary.proofNotRun', 'The whole sequence was not replayed.'),
  ];
  if (summary.unresolved_creases > 0) {
    lines.push(
      t('dialogs:instructions.summary.unresolved', {
        count: summary.unresolved_creases,
        defaultValue_one: '1 fold line has no construction and no label.',
        defaultValue_other: '{{count}} fold lines have no construction and no label.',
      })
    );
  }
  lines.push(stopReasonWords(t, summary.stop_reason));
  return lines;
}

/** Why a failed plan failed, in the engine's words when it gave any. */
export function failureWords(
  t: TFunction,
  plan: Pick<Plan, 'refusal' | 'failure' | 'summary'>
): string {
  return plan.refusal?.message ?? plan.failure ?? stopReasonWords(t, plan.summary.stop_reason);
}

export function stageWords(t: TFunction, stage: InstructionsStage): string {
  switch (stage) {
    case 'opening':
      return t('dialogs:instructions.stage.opening', 'Reading the crease pattern');
    case 'choosing':
      return t('dialogs:instructions.stage.choosing', 'Choosing the finished form');
    case 'searching':
      return t('dialogs:instructions.stage.searching', 'Searching for moves');
    case 'building':
      return t(
        'dialogs:instructions.stage.building',
        'Locating creases and replaying the sequence'
      );
  }
}

/** A run that ended without a plan: the engine's words, except for the refusals this app makes itself. */
export function runRefusalWords(t: TFunction, refusal: RunRefusal): string {
  switch (refusal.code) {
    case 'no_pattern':
      return t(
        'dialogs:instructions.refusal.noPattern',
        'There is no crease pattern to make instructions for.'
      );
    case 'no_finished_form':
      return t(
        'dialogs:instructions.refusal.noFinishedForm',
        'No finished form was found for this crease pattern.'
      );
    case 'sequence_unavailable':
      return t(
        'dialogs:instructions.refusal.unavailable',
        'Make instructions is not available in this build.'
      );
    case 'plan_unreadable':
      return t(
        'dialogs:instructions.refusal.unreadable',
        'The plan could not be read, so it was not used.'
      );
    default:
      return refusal.message;
  }
}

export function builtWords(t: TFunction, kind: BuiltOutputKind): string {
  switch (kind) {
    case 'cards':
      return t('dialogs:instructions.built.cards', 'Precrease cards');
    case 'fold-sequence':
      return t('dialogs:instructions.built.foldSequence', 'Fold sequence');
    case 'diagram':
      return t('dialogs:instructions.built.diagram', 'Diagram');
  }
}

const OUTPUT_REFUSALS: Record<
  Exclude<OutputRefusal, 'fold-draft-refused'>,
  (t: TFunction) => string
> = {
  'no-plan': (t) =>
    t('dialogs:instructions.outputRefusal.noPlan', 'There is no plan to build this from.'),
  'no-cards': (t) =>
    t('dialogs:instructions.outputRefusal.noCards', 'This plan makes no precreases.'),
  'fold-draft-unreadable': (t) =>
    t(
      'dialogs:instructions.outputRefusal.unreadable',
      'The Fold sequence has a step this version of Ori Studio cannot read.'
    ),
  'fold-sequence-not-added': (t) =>
    t('dialogs:instructions.outputRefusal.notAdded', 'The Fold sequence could not be added.'),
  'cards-refused': (t) =>
    t('dialogs:instructions.outputRefusal.cards', 'The cards could not be added to the Diagram.'),
  'capture-failed': (t) =>
    t(
      'dialogs:instructions.outputRefusal.capture',
      'Fold could not draw the steps, so none were added.'
    ),
  'diagram-refused': (t) =>
    t('dialogs:instructions.outputRefusal.diagram', 'The Diagram could not take the steps.'),
};

export function verbRefusalWords(t: TFunction, refusal: VerbRefusal): string {
  if (refusal.reason === 'fold-draft-refused') {
    return t(
      'dialogs:instructions.outputRefusal.draft',
      'The Fold sequence could not be made. Step {{step}}.',
      {
        step: (refusal.step ?? 0) + 1,
      }
    );
  }
  return OUTPUT_REFUSALS[refusal.reason](t);
}
