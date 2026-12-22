/**
 * The live Make instructions run, and the identity that lets a late answer be
 * dropped. After `engine/cpExactSolveRuns.ts`: a module registry rather than a
 * store slice, shaped for `useSyncExternalStore`.
 *
 * **One run at a time.** A second Make instructions while a run is live finds
 * the live one (`beginInstructionsRun` answers it), and the dialog opens on it.
 *
 * **A run is live exactly while it is registered.** Cancel removes it at once,
 * before the worker has finished dying, so the next run can begin. Whatever the
 * cancelled run still says reaches {@link endInstructionsRun} with a `runId`
 * that is no longer current, and is dropped: nothing an old run says may land
 * in a newer run's place.
 */
import type { InstructionsStage } from './runInstructions';

export interface InstructionsRun {
  /** Minted here, never by the caller. */
  readonly runId: number;
  /** `Date.now()` at the start: what an elapsed-time readout is measured from. */
  readonly startedAt: number;
  readonly stage: InstructionsStage;
  /** States searched so far. */
  readonly states: number;
  /** Search time so far, in milliseconds. */
  readonly elapsedMs: number;
  /** Stop has been pressed and the search has not yet ended. */
  readonly stopping: boolean;
}

export interface BegunInstructionsRun {
  readonly run: InstructionsRun;
  /** Aborts on Cancel. */
  readonly signal: AbortSignal;
  /** Aborts on Stop. */
  readonly stopSignal: AbortSignal;
}

let nextRunId = 1;
let live: InstructionsRun | null = null;
let cancel: AbortController | null = null;
let stop: AbortController | null = null;
let terminate: (() => void) | null = null;
const listeners = new Set<() => void>();

function publish(next: InstructionsRun | null): void {
  live = next;
  for (const listener of [...listeners]) {
    try {
      listener();
    } catch (error) {
      console.error('[ori-studio] instructions run listener failed', error);
    }
  }
}

/** The live run, or null. Stable by reference between changes: a `useSyncExternalStore` snapshot. */
export function instructionsRunSnapshot(): InstructionsRun | null {
  return live;
}

export function subscribeInstructionsRun(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

/** Whether `runId` is the live run: the test a late answer must pass. */
export function isCurrentInstructionsRun(runId: number): boolean {
  return live?.runId === runId;
}

/** Register a run, or answer the live one when there is one: `{ busy }`. */
export function beginInstructionsRun(): BegunInstructionsRun | { readonly busy: InstructionsRun } {
  if (live) return { busy: live };
  cancel = new AbortController();
  stop = new AbortController();
  terminate = null;
  const run: InstructionsRun = {
    runId: nextRunId++,
    startedAt: Date.now(),
    stage: 'opening',
    states: 0,
    elapsedMs: 0,
    stopping: false,
  };
  publish(run);
  return { run, signal: cancel.signal, stopSignal: stop.signal };
}

/** Say how the run ends: what Cancel does to its worker. */
export function bindInstructionsRunTerminate(runId: number, end: () => void): void {
  if (isCurrentInstructionsRun(runId)) terminate = end;
}

export function setInstructionsRunProgress(
  runId: number,
  progress: { stage: InstructionsStage; states: number; elapsedMs: number }
): void {
  if (live?.runId !== runId) return;
  publish({ ...live, ...progress });
}

/**
 * Stop the search of the live run: it keeps what it found. False when `runId`
 * is not live, or is not searching.
 */
export function requestInstructionsStop(runId: number): boolean {
  if (live?.runId !== runId || live.stage !== 'searching' || live.stopping) return false;
  publish({ ...live, stopping: true });
  stop?.abort();
  return true;
}

/** Cancel the run: it ends now, whatever its stage, and its answer will be dropped. */
export function cancelInstructionsRun(runId: number): boolean {
  if (live?.runId !== runId) return false;
  const end = terminate;
  const abort = cancel;
  publish(null);
  cancel = null;
  stop = null;
  terminate = null;
  abort?.abort();
  end?.();
  return true;
}

/**
 * The run has finished. True when it was still the live run, so its answer may
 * be used; false when it was cancelled or superseded, so it must be dropped.
 */
export function endInstructionsRun(runId: number): boolean {
  if (live?.runId !== runId) return false;
  const end = terminate;
  publish(null);
  cancel = null;
  stop = null;
  terminate = null;
  end?.();
  return true;
}

export function resetInstructionsRuns(): void {
  cancel?.abort();
  cancel = null;
  stop = null;
  terminate = null;
  live = null;
  listeners.clear();
}
