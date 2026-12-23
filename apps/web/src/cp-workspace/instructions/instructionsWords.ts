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
import type { Plan, PlanOp, PlanStatus, StopReason, WorkingOrder } from './planTypes';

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

/**
 * Why the search ended. A build without move search (spec 8.4) tries no
 * named move, so its search ends at once: it found a known base, or nothing
 * to try, and says so rather than describing a search.
 */
export function stopReasonWords(t: TFunction, reason: StopReason, moveSearch: boolean): string {
  if (!moveSearch && reason === 'complete') {
    return t(
      'dialogs:instructions.stop.baseWithoutSearch',
      'The finished form is a known base, folded from its stored sequence.'
    );
  }
  if (!moveSearch && reason === 'exhausted') {
    return t(
      'dialogs:instructions.stop.noSearch',
      'No named moves were tried, because this build does not search for them.'
    );
  }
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
export function summaryWords(
  t: TFunction,
  plan: Pick<Plan, 'summary'>,
  moveSearch: boolean
): string[] {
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
  lines.push(stopReasonWords(t, summary.stop_reason, moveSearch));
  return lines;
}

/** Why a failed plan failed, in the engine's words when it gave any. */
export function failureWords(
  t: TFunction,
  plan: Pick<Plan, 'refusal' | 'failure' | 'summary'>,
  moveSearch: boolean
): string {
  return (
    plan.refusal?.message ??
    plan.failure ??
    stopReasonWords(t, plan.summary.stop_reason, moveSearch)
  );
}

/** The mountains and valleys a guided collapse folds, by the letter each is named with. */
function collapseLetters(op: PlanOp): { mountains: number; valleys: number } | null {
  const named = op.op === 'collapse' ? (op.named as { creases?: unknown } | undefined) : undefined;
  if (!named || !Array.isArray(named.creases)) return null;
  const to = named.creases.map((crease) => (crease as { to?: unknown }).to);
  return {
    mountains: to.filter((letter) => letter === 'mountain').length,
    valleys: to.filter((letter) => letter === 'valley').length,
  };
}

/**
 * What the guided collapse step says (spec 6.4): sharpen its creases first,
 * mountains and valleys apart. Null when the step is not a collapse.
 */
export function collapseWords(t: TFunction, op: PlanOp): string | null {
  const letters = collapseLetters(op);
  if (!letters) return null;
  const groups = [
    letters.mountains > 0
      ? t('dialogs:instructions.collapse.mountains', {
          count: letters.mountains,
          defaultValue_one: 'the mountain fold',
          defaultValue_other: 'the {{count}} mountain folds',
        })
      : null,
    letters.valleys > 0
      ? t('dialogs:instructions.collapse.valleys', {
          count: letters.valleys,
          defaultValue_one: 'the valley fold',
          defaultValue_other: 'the {{count}} valley folds',
        })
      : null,
  ].filter((group): group is string => group !== null);
  if (groups.length === 0) return null;
  const sharpen =
    groups.length === 2
      ? t(
          'dialogs:instructions.collapse.sharpenBoth',
          'Before collapsing, sharpen every crease: first {{first}}, then {{second}}.',
          { first: groups[0], second: groups[1] }
        )
      : t(
          'dialogs:instructions.collapse.sharpenOne',
          'Before collapsing, sharpen every crease: {{group}}.',
          { group: groups[0] }
        );
  return `${sharpen} ${t(
    'dialogs:instructions.collapse.together',
    'Then collapse the paper along them into the finished form.'
  )}`;
}

/** The mirror pairs of a working order, as the numbers its picture gives the areas: each pair once, the lower number first. */
export function mirrorPairs(order: WorkingOrder): [number, number][] {
  return order.areas.flatMap((area, i): [number, number][] =>
    area.mirror !== null && area.mirror > i ? [[i + 1, area.mirror + 1]] : []
  );
}

/**
 * What the working-order step says (spec 6.4): the sentence that calls the
 * order a suggestion, which area comes first, the order outwards, and which
 * areas are mirror images and so are worked as pairs. Areas are named by the
 * numbers their picture gives them, never by where they lie. `sheet` is the
 * paper's size, which tells whether the first area is inside the paper.
 */
export function orderWords(
  t: TFunction,
  order: WorkingOrder,
  sheet: { readonly width: number; readonly height: number } | null
): string {
  const first = order.areas[0];
  if (!first) return '';
  const [x, y] = first.vertex;
  const inside = sheet !== null && x > 0 && y > 0 && x < sheet.width && y < sheet.height;
  const sentences = [
    t(
      'dialogs:instructions.collapse.order.note',
      'Suggested order. The areas fold together, so expect to move between them.'
    ),
    order.areas.length > 1
      ? t(
          'dialogs:instructions.collapse.order.numbered',
          'The picture numbers the areas from 1 to {{last}}.',
          { last: order.areas.length }
        )
      : null,
    inside
      ? t(
          'dialogs:instructions.collapse.order.startInside',
          'Start with area 1, the point inside the paper where the most creases meet.'
        )
      : t('dialogs:instructions.collapse.order.start', 'Start with area 1.'),
    order.areas.length > 1
      ? t(
          'dialogs:instructions.collapse.order.outwards',
          'Then work outwards along the creases, in the order of the numbers.'
        )
      : null,
  ];
  const pairs = mirrorPairs(order);
  if (pairs.length === 1) {
    sentences.push(
      t(
        'dialogs:instructions.collapse.order.mirrorOne',
        'Areas {{first}} and {{second}} are mirror images of each other, so work them as a pair.',
        { first: pairs[0]![0], second: pairs[0]![1] }
      )
    );
  } else if (pairs.length > 1) {
    const named = pairs.map(([first, second]) =>
      t('dialogs:instructions.collapse.order.pair', '{{first}} and {{second}}', { first, second })
    );
    sentences.push(
      t(
        'dialogs:instructions.collapse.order.mirrorMany',
        'These areas are mirror images of each other, so work each pair together: {{pairs}}.',
        { pairs: named.join(', ') }
      )
    );
  }
  return sentences.filter((sentence): sentence is string => sentence !== null).join(' ');
}

/** The first picture of the finished model a Diagram the instructions build ends with. */
export function finishedWords(t: TFunction): string {
  return t('dialogs:instructions.finished', 'The finished model.');
}

/** The picture after it: the same model seen from the back. */
export function finishedBackWords(t: TFunction): string {
  return t('dialogs:instructions.finishedBack', 'The finished model, seen from the back.');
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
    return refusal.step === undefined
      ? t('dialogs:instructions.outputRefusal.draftNoStep', 'The Fold sequence could not be made.')
      : t(
          'dialogs:instructions.outputRefusal.draft',
          'The Fold sequence could not be made. Step {{step}}.',
          { step: refusal.step }
        );
  }
  return OUTPUT_REFUSALS[refusal.reason](t);
}
