/**
 * Make instructions from start to a kept record: register the run, read the
 * pattern, drive the session, and keep the plan, or say why there is none.
 *
 * Everything outside the run itself is a dependency, so this is tested with a
 * scripted session and no store: `StartDeps` is bound to the real runtime, the
 * store and the Layer order dialog by `useInstructionsRun`.
 *
 * A run's answer is used only if its run is still the live one when it lands.
 * Cancel removes the run at once, so a plan that arrives after it, or after a
 * newer run began, is dropped and nothing of it is kept.
 */
import {
  beginInstructionsRun,
  bindInstructionsRunTerminate,
  endInstructionsRun,
  setInstructionsRunProgress,
  type InstructionsRun,
} from './instructionsRuns';
import type {
  InstructionLimits,
  InstructionsOpenInput,
  InstructionsSession,
  SequenceCapabilities,
} from './instructionsPort';
import { recordOf, type InstructionsRecord } from './instructionsRecord';
import type { FormChoice, InstructionsOutcome } from './runInstructions';
import { runInstructions } from './runInstructions';
import type { InstructionsForms, InstructionsSessionPort } from './instructionsPort';
import type { RunRefusal } from './instructionsDialogStore';

export interface ExportedPattern {
  readonly input: InstructionsOpenInput;
  /** `projectCpRevision` of the pattern the input was read from. */
  readonly cpRevision: string;
  /** The load of the document it was read from. */
  readonly loadSerial: number;
}

export interface StartDeps {
  readonly openSession: () => InstructionsSession;
  /** The pattern as the session reads it, or null when there is none to read. */
  readonly exportPattern: () => Promise<ExportedPattern | null>;
  readonly capabilities: () => Promise<SequenceCapabilities>;
  readonly chooseForm: (
    signal: AbortSignal
  ) => (port: InstructionsSessionPort, forms: InstructionsForms) => Promise<FormChoice>;
  readonly limits: InstructionLimits;
  /** The load of the document now open; a run for another one is dropped. */
  readonly currentLoadSerial: () => number | null;
  readonly keep: (loadSerial: number, record: InstructionsRecord) => void;
  readonly refuse: (refusal: RunRefusal | null) => void;
}

export type StartResult =
  | { readonly status: 'kept'; readonly record: InstructionsRecord }
  | { readonly status: 'refused'; readonly refusal: RunRefusal }
  /** The pattern could not be read, or a run is live already. */
  | { readonly status: 'busy'; readonly run: InstructionsRun }
  | { readonly status: 'dropped' };

export const NO_PATTERN: RunRefusal = {
  stage: 'opening',
  code: 'no_pattern',
  message: 'There is no crease pattern to make instructions for.',
};

export async function startInstructions(deps: StartDeps): Promise<StartResult> {
  const begun = beginInstructionsRun();
  if ('busy' in begun) return { status: 'busy', run: begun.busy };
  const { run, signal, stopSignal } = begun;
  const session = deps.openSession();
  bindInstructionsRunTerminate(run.runId, () => session.terminate());
  deps.refuse(null);

  const finish = (refusal: RunRefusal): StartResult => {
    if (!endInstructionsRun(run.runId)) return { status: 'dropped' };
    deps.refuse(refusal);
    return { status: 'refused', refusal };
  };

  try {
    const exported = await deps.exportPattern();
    if (signal.aborted) return { status: 'dropped' };
    if (!exported) return finish(NO_PATTERN);

    const outcome: InstructionsOutcome = await runInstructions({
      session,
      input: exported.input,
      limits: deps.limits,
      chooseForm: deps.chooseForm(signal),
      signal,
      stopSignal,
      onProgress: (progress) => setInstructionsRunProgress(run.runId, progress),
    });
    if (outcome.status === 'cancelled') {
      // Cancel has ended the run already; the owner closing the choice has not.
      endInstructionsRun(run.runId);
      return { status: 'dropped' };
    }
    if (outcome.status === 'refused') {
      return finish({ stage: outcome.stage, code: outcome.code, message: outcome.message });
    }
    const build = await deps.capabilities();
    const current = endInstructionsRun(run.runId);
    if (!current || deps.currentLoadSerial() !== exported.loadSerial) return { status: 'dropped' };
    const record = recordOf(outcome, exported.cpRevision, build);
    deps.keep(exported.loadSerial, record);
    return { status: 'kept', record };
  } catch (error) {
    const said = error as { code?: unknown; message?: unknown } | null;
    return finish({
      stage: 'opening',
      code: typeof said?.code === 'string' ? said.code : 'sequence_failed',
      message: typeof said?.message === 'string' ? said.message : String(error),
    });
  }
}
