import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  beginInstructionsRun,
  bindInstructionsRunTerminate,
  cancelInstructionsRun,
  endInstructionsRun,
  instructionsRunSnapshot,
  isCurrentInstructionsRun,
  requestInstructionsStop,
  resetInstructionsRuns,
  setInstructionsRunProgress,
  subscribeInstructionsRun,
} from './instructionsRuns';

function begin() {
  const begun = beginInstructionsRun();
  if ('busy' in begun) throw new Error('a run was already live');
  return begun;
}

afterEach(resetInstructionsRuns);

describe('the run registry', () => {
  it('lets one run be live at a time and tells a second which one it is', () => {
    const first = begin();
    const second = beginInstructionsRun();
    expect('busy' in second && second.busy.runId).toBe(first.run.runId);
  });

  it('mints a new run id for each run', () => {
    const first = begin();
    endInstructionsRun(first.run.runId);
    const second = begin();
    expect(second.run.runId).not.toBe(first.run.runId);
  });

  it('publishes progress to subscribers, and only for the live run', () => {
    const listener = vi.fn();
    subscribeInstructionsRun(listener);
    const { run } = begin();
    listener.mockClear();
    setInstructionsRunProgress(run.runId, { stage: 'searching', states: 12, elapsedMs: 300 });
    expect(instructionsRunSnapshot()).toMatchObject({
      stage: 'searching',
      states: 12,
      elapsedMs: 300,
    });
    expect(listener).toHaveBeenCalledOnce();
    listener.mockClear();
    setInstructionsRunProgress(run.runId + 1, { stage: 'building', states: 0, elapsedMs: 0 });
    expect(listener).not.toHaveBeenCalled();
  });

  it('stops only a run that is searching', () => {
    const { run, stopSignal } = begin();
    expect(requestInstructionsStop(run.runId)).toBe(false);
    setInstructionsRunProgress(run.runId, { stage: 'searching', states: 1, elapsedMs: 1 });
    expect(requestInstructionsStop(run.runId)).toBe(true);
    expect(stopSignal.aborted).toBe(true);
    expect(instructionsRunSnapshot()?.stopping).toBe(true);
    expect(requestInstructionsStop(run.runId)).toBe(false);
  });

  it('cancels at any stage: aborts, ends the worker and frees the registry', () => {
    const { run, signal } = begin();
    const end = vi.fn();
    bindInstructionsRunTerminate(run.runId, end);
    expect(cancelInstructionsRun(run.runId)).toBe(true);
    expect(signal.aborted).toBe(true);
    expect(end).toHaveBeenCalledOnce();
    expect(instructionsRunSnapshot()).toBeNull();
  });

  it('drops the late answer of a cancelled run, even after a new run has begun', () => {
    const old = begin();
    cancelInstructionsRun(old.run.runId);
    const next = begin();
    expect(endInstructionsRun(old.run.runId)).toBe(false);
    expect(isCurrentInstructionsRun(next.run.runId)).toBe(true);
    expect(instructionsRunSnapshot()?.runId).toBe(next.run.runId);
    expect(endInstructionsRun(next.run.runId)).toBe(true);
  });

  it('ends the worker of a run that finishes', () => {
    const { run } = begin();
    const end = vi.fn();
    bindInstructionsRunTerminate(run.runId, end);
    expect(endInstructionsRun(run.runId)).toBe(true);
    expect(end).toHaveBeenCalledOnce();
  });
});
