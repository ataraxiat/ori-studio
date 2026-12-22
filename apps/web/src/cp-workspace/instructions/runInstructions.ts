/**
 * One Make instructions run over a session port: open the pattern, list its
 * finished forms, have one chosen, search in slices, then build the plan.
 *
 * - **Progress.** The stage is reported as each begins, and the states searched
 *   and time taken after every search slice.
 * - **Stop** ends the search early and keeps what it found: the driver calls
 *   `stop()` and then `complete()`, so the plan says `stopped`.
 * - **Cancel** ends the run at any stage and returns nothing. The runtime
 *   terminates the worker, which rejects every call still in flight; the driver
 *   also stops waiting on its own, so a port that never answers cannot hold a
 *   cancelled run.
 * - **A refusal** at any stage ends the run with the engine's own words.
 *
 * No React, no store, no worker: the port is the only door.
 */
import {
  isRefused,
  type CompleteAnswer,
  type InstructionLimits,
  type InstructionsOpenInput,
  type InstructionsForms,
  type InstructionsSession,
  type InstructionsSessionPort,
  type Refused,
} from './instructionsPort';
import type { FoldDraft, Plan } from './planTypes';
import { PlanReadError, readFoldDraft, readPlan } from './readPlan';

export type InstructionsStage = 'opening' | 'choosing' | 'searching' | 'building';

export interface InstructionsProgress {
  readonly stage: InstructionsStage;
  /** States searched so far; 0 before the search begins. */
  readonly states: number;
  readonly elapsedMs: number;
}

export type FoldDraftOutcome =
  FoldDraft | { readonly refused: { readonly step: number; readonly reason: string } };

export type InstructionsOutcome =
  | { readonly status: 'done'; readonly plan: Plan; readonly foldDraft: FoldDraftOutcome }
  | {
      readonly status: 'refused';
      readonly stage: InstructionsStage;
      readonly code: string;
      readonly message: string;
    }
  | { readonly status: 'cancelled' };

/** How the owner's pick of a finished form ended. */
export type FormChoice = 'picked' | 'cancelled' | Refused;

export interface RunInstructionsOptions {
  readonly session: InstructionsSession;
  readonly input: InstructionsOpenInput;
  readonly limits: InstructionLimits;
  /** Choose among the finished forms: several are picked by the owner, one is taken as it is. */
  readonly chooseForm: (
    port: InstructionsSessionPort,
    forms: InstructionsForms
  ) => Promise<FormChoice>;
  /** Cancel: ends the run and drops its result. */
  readonly signal: AbortSignal;
  /** Stop: ends the search and builds the plan from what it found. */
  readonly stopSignal?: AbortSignal;
  readonly onProgress: (progress: InstructionsProgress) => void;
  /** How long each search call may run; the dialog updates between calls. */
  readonly sliceMs?: number;
}

export const SEARCH_SLICE_MS = 100;

class Cancelled extends Error {}

function refusedBy(stage: InstructionsStage, refusal: Refused): InstructionsOutcome {
  return { status: 'refused', stage, ...refusal.refusal };
}

function errorOutcome(stage: InstructionsStage, error: unknown): InstructionsOutcome {
  const said = error as { code?: unknown; message?: unknown } | null;
  const code = typeof said?.code === 'string' ? said.code : 'sequence_failed';
  const message = typeof said?.message === 'string' ? said.message : String(error);
  return { status: 'refused', stage, code, message };
}

function readAnswer(answer: CompleteAnswer): InstructionsOutcome {
  try {
    const plan = readPlan(answer.plan);
    const foldDraft: FoldDraftOutcome =
      'foldDraft' in answer
        ? readFoldDraft(answer.foldDraft, plan)
        : { refused: answer.foldDraftRefused };
    return { status: 'done', plan, foldDraft };
  } catch (error) {
    if (error instanceof PlanReadError) return errorOutcome('building', error);
    throw error;
  }
}

export async function runInstructions(
  options: RunInstructionsOptions
): Promise<InstructionsOutcome> {
  const { session, input, limits, signal, stopSignal, onProgress } = options;
  const sliceMs = options.sliceMs ?? SEARCH_SLICE_MS;
  let stage: InstructionsStage = 'opening';

  const cancelled = new Promise<never>((_resolve, reject) => {
    if (signal.aborted) reject(new Cancelled());
    signal.addEventListener('abort', () => reject(new Cancelled()), { once: true });
  });
  cancelled.catch(() => undefined);
  const until = async <T>(pending: Promise<T>): Promise<T> => {
    const value = await Promise.race([pending, cancelled]);
    if (signal.aborted) throw new Cancelled();
    return value;
  };
  const enter = (next: InstructionsStage, states = 0, elapsedMs = 0) => {
    stage = next;
    onProgress({ stage, states, elapsedMs });
  };

  if (signal.aborted) return { status: 'cancelled' };
  try {
    enter('opening');
    const opened = await until(session.open(input, limits));
    if (isRefused(opened)) return refusedBy(stage, opened);
    const port = opened;

    const forms = await until(port.forms());
    if (isRefused(forms)) return refusedBy(stage, forms);
    if (forms.count.orders === 0) {
      return {
        status: 'refused',
        stage,
        code: 'no_finished_form',
        message: 'No finished form was found for this crease pattern.',
      };
    }

    enter('choosing');
    const choice = await until(options.chooseForm(port, forms));
    if (choice === 'cancelled') return { status: 'cancelled' };
    if (choice !== 'picked') return refusedBy(stage, choice);

    enter('searching');
    for (;;) {
      if (stopSignal?.aborted) {
        await until(port.stop());
        break;
      }
      const slice = await until(port.search(sliceMs));
      onProgress({ stage: 'searching', states: slice.states, elapsedMs: slice.elapsedMs });
      if (slice.done !== null) break;
    }

    enter('building');
    const answer = await until(port.complete());
    return readAnswer(answer);
  } catch (error) {
    if (error instanceof Cancelled || signal.aborted) return { status: 'cancelled' };
    return errorOutcome(stage, error);
  }
}
