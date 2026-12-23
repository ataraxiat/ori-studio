/**
 * The verbs the Instructions dialog offers, as plain data: what each is
 * called, whether it can act now, why not, and what it does. After
 * `folded/foldedFigureActions.ts`: no React and no store, so the dialog draws
 * them and a test reads them.
 *
 * - **While a run is live** the dialog offers Stop, during the search only, and
 *   Cancel at every stage.
 * - **Otherwise** it offers Make (again), and the three outputs when there is a
 *   plan to build them from.
 */
import type { TFunction } from 'i18next';
import type { ControlVerb } from '../../lib/controlVerb';
import { planStepNumber } from './instructionSteps';
import { cardsOf } from './buildInstructionsOutputs';
import type { BuiltOutputKind, InstructionsRecord } from './instructionsRecord';
import type { InstructionsRun } from './instructionsRuns';

export interface InstructionsVerb extends ControlVerb {
  id: 'make' | 'stop' | 'cancel' | BuiltOutputKind;
}

export interface InstructionsVerbState {
  readonly run: InstructionsRun | null;
  readonly record: InstructionsRecord | null;
  /** The output being built now. */
  readonly building: BuiltOutputKind | null;
}

export interface InstructionsVerbCallbacks {
  readonly make: () => void;
  readonly stop: () => void;
  readonly cancel: () => void;
  readonly build: (kind: BuiltOutputKind) => void;
}

export interface InstructionsVerbs {
  readonly make: InstructionsVerb;
  /** Present only while a search is running. */
  readonly stop: InstructionsVerb | null;
  /** Present while a run is live. */
  readonly cancel: InstructionsVerb | null;
  /** The three outputs, present when there is a record and no run. */
  readonly outputs: readonly InstructionsVerb[];
}

export function instructionsVerbs(
  t: TFunction,
  { run, record, building }: InstructionsVerbState,
  on: InstructionsVerbCallbacks
): InstructionsVerbs {
  const busy = run !== null || building !== null;
  const make: InstructionsVerb = {
    id: 'make',
    label: record
      ? t('dialogs:instructions.verb.makeAgain', 'Make again')
      : t('dialogs:instructions.verb.make', 'Make instructions'),
    disabled: busy,
    run: on.make,
  };
  const stop: InstructionsVerb | null =
    run && run.stage === 'searching'
      ? {
          id: 'stop',
          label: run.stopping
            ? t('dialogs:instructions.verb.stopping', 'Stopping…')
            : t('dialogs:instructions.verb.stop', 'Stop'),
          disabled: run.stopping,
          run: on.stop,
        }
      : null;
  const cancel: InstructionsVerb | null = run
    ? {
        id: 'cancel',
        label: t('dialogs:instructions.verb.cancel', 'Cancel'),
        disabled: false,
        run: on.cancel,
      }
    : null;
  return {
    make,
    stop,
    cancel,
    outputs: record && !run ? outputVerbs(t, record, building, on.build) : [],
  };
}

function outputVerbs(
  t: TFunction,
  record: InstructionsRecord,
  building: BuiltOutputKind | null,
  build: (kind: BuiltOutputKind) => void
): InstructionsVerb[] {
  const failed = record.plan.status === 'failed' || record.plan.steps.length === 0;
  const noPlan = t('dialogs:instructions.verb.noPlan', 'There is no plan to build this from');
  const refusedAt =
    'refused' in record.foldDraft
      ? planStepNumber(record.plan, record.foldDraft.refused.step)
      : null;
  const refused =
    'refused' in record.foldDraft
      ? refusedAt === null
        ? t(
            'dialogs:instructions.verb.foldRefusedNoStep',
            'The Fold sequence could not be made: {{reason}}',
            { reason: record.foldDraft.refused.reason }
          )
        : t(
            'dialogs:instructions.verb.foldRefused',
            'The Fold sequence could not be made. Step {{step}}: {{reason}}',
            { step: refusedAt, reason: record.foldDraft.refused.reason }
          )
      : null;
  const noCards = cardsOf(record, 1).length === 0;
  const verb = (
    id: BuiltOutputKind,
    label: string,
    hint: string | undefined
  ): InstructionsVerb => ({
    id,
    label,
    ...(hint ? { hint } : {}),
    disabled: hint !== undefined || building !== null,
    run: () => build(id),
  });
  return [
    verb(
      'cards',
      t('dialogs:instructions.verb.cards', 'Precrease cards in the Diagram'),
      failed
        ? noPlan
        : noCards
          ? t('dialogs:instructions.verb.noCards', 'This plan makes no precreases')
          : undefined
    ),
    verb(
      'fold-sequence',
      t('dialogs:instructions.verb.foldSequence', 'Fold sequence'),
      failed ? noPlan : (refused ?? undefined)
    ),
    verb(
      'diagram',
      t('dialogs:instructions.verb.diagram', 'Diagram'),
      failed ? noPlan : (refused ?? undefined)
    ),
  ];
}
