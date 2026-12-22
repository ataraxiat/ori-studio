import { afterEach, describe, expect, it, vi } from 'vitest';
import { DEFAULT_INSTRUCTION_LIMITS } from './instructionsPort';
import { fakePort, fakeSession, refusal } from './fakeSessionPort';
import type { InstructionsRecord } from './instructionsRecord';
import {
  cancelInstructionsRun,
  instructionsRunSnapshot,
  requestInstructionsStop,
  resetInstructionsRuns,
} from './instructionsRuns';
import { startInstructions, type StartDeps } from './startInstructions';

const BUILD = { planVersion: 1, toolVersion: '0.14.0', engineVersion: 10, moveSearch: false };

function deps(
  port: ReturnType<typeof fakePort> | ReturnType<typeof refusal>,
  extra: Partial<StartDeps> = {}
) {
  const kept: [number, InstructionsRecord][] = [];
  const refusals: unknown[] = [];
  const terminated = vi.fn();
  const value: StartDeps = {
    openSession: () => fakeSession(port, { onTerminate: terminated }),
    exportPattern: async () => ({
      input: { foldText: '{}', cpJson: '{}' },
      cpRevision: 'rev-1',
      loadSerial: 5,
    }),
    capabilities: async () => BUILD,
    chooseForm: () => async () => 'picked',
    limits: DEFAULT_INSTRUCTION_LIMITS,
    currentLoadSerial: () => 5,
    keep: (serial, record) => kept.push([serial, record]),
    refuse: (refusal) => refusals.push(refusal),
    ...extra,
  };
  return { value, kept, refusals, terminated };
}

afterEach(resetInstructionsRuns);

describe('startInstructions', () => {
  it('keeps the plan as a record for the document it was made for', async () => {
    const { value, kept, terminated } = deps(fakePort());
    const result = await startInstructions(value);
    expect(result.status).toBe('kept');
    expect(kept).toHaveLength(1);
    const [serial, record] = kept[0]!;
    expect(serial).toBe(5);
    expect(record.cpRevision).toBe('rev-1');
    expect(record.madeWith).toEqual({
      engineVersion: 10,
      toolVersion: '0.14.0',
      moveSearch: false,
    });
    expect(record.plan.status).toBe('move_by_move');
    expect(instructionsRunSnapshot()).toBeNull();
    expect(terminated).toHaveBeenCalled();
  });

  it('keeps the record of a Stopped run, whose plan says stopped', async () => {
    const port = fakePort({ onSearch: () => requestStop() });
    const requestStop = () => {
      const run = instructionsRunSnapshot()!;
      requestInstructionsStop(run.runId);
    };
    const { value, kept } = deps(port);
    const result = await startInstructions(value);
    expect(result.status).toBe('kept');
    expect(port.calls).toContain('stop');
    expect(port.calls.indexOf('stop')).toBeLessThan(port.calls.indexOf('complete'));
    expect(kept).toHaveLength(1);
  });

  it('answers a second Make instructions with the run that is live', async () => {
    const port = fakePort({ hang: 'forms' });
    const first = startInstructions(deps(port).value);
    await vi.waitFor(() => expect(instructionsRunSnapshot()).not.toBeNull());
    const second = await startInstructions(deps(fakePort()).value);
    expect(second).toMatchObject({
      status: 'busy',
      run: { runId: instructionsRunSnapshot()!.runId },
    });
    cancelInstructionsRun(instructionsRunSnapshot()!.runId);
    await first;
  });

  it('keeps nothing from a run that was cancelled, and ends its worker', async () => {
    const port = fakePort({ hang: 'search' });
    const { value, kept, terminated } = deps(port);
    const started = startInstructions(value);
    await vi.waitFor(() => expect(port.calls).toContain('search'));
    cancelInstructionsRun(instructionsRunSnapshot()!.runId);
    await expect(started).resolves.toEqual({ status: 'dropped' });
    expect(kept).toEqual([]);
    expect(terminated).toHaveBeenCalled();
    expect(instructionsRunSnapshot()).toBeNull();
  });

  it('drops a plan that lands after its run was cancelled and a newer run began', async () => {
    let release = () => {};
    const held = new Promise<void>((resolve) => (release = resolve));
    const old = deps(fakePort(), {
      capabilities: async () => {
        await held;
        return BUILD;
      },
    });
    const oldRun = startInstructions(old.value);
    await vi.waitFor(() => expect(instructionsRunSnapshot()?.stage).toBe('building'));
    cancelInstructionsRun(instructionsRunSnapshot()!.runId);
    const fresh = deps(fakePort());
    const newRun = await startInstructions(fresh.value);
    release();
    await expect(oldRun).resolves.toEqual({ status: 'dropped' });
    expect(newRun.status).toBe('kept');
    expect(old.kept).toEqual([]);
    expect(fresh.kept).toHaveLength(1);
  });

  it('drops the plan when another document has been opened meanwhile', async () => {
    const { value, kept } = deps(fakePort(), { currentLoadSerial: () => 6 });
    await expect(startInstructions(value)).resolves.toEqual({ status: 'dropped' });
    expect(kept).toEqual([]);
  });

  it('says what the engine said when the pattern is refused', async () => {
    const { value, kept, refusals } = deps(refusal('read_unassigned', 'A crease has no letter.'));
    const result = await startInstructions(value);
    expect(result).toEqual({
      status: 'refused',
      refusal: { stage: 'opening', code: 'read_unassigned', message: 'A crease has no letter.' },
    });
    expect(refusals.at(-1)).toMatchObject({ code: 'read_unassigned' });
    expect(kept).toEqual([]);
    expect(instructionsRunSnapshot()).toBeNull();
  });

  it('refuses when there is no pattern to read', async () => {
    const { value } = deps(fakePort(), { exportPattern: async () => null });
    await expect(startInstructions(value)).resolves.toMatchObject({
      status: 'refused',
      refusal: { code: 'no_pattern' },
    });
  });

  it('ends the run when the owner closes the choice of form', async () => {
    const { value, kept } = deps(fakePort(), { chooseForm: () => async () => 'cancelled' });
    await expect(startInstructions(value)).resolves.toEqual({ status: 'dropped' });
    expect(kept).toEqual([]);
    expect(instructionsRunSnapshot()).toBeNull();
  });

  it('ends the run with the words of a session that is not in this build', async () => {
    const { value } = deps(fakePort(), {
      openSession: () => ({
        open: async () => {
          throw Object.assign(new Error('Make instructions is not available in this build.'), {
            code: 'sequence_unavailable',
          });
        },
        terminate: () => undefined,
      }),
    });
    await expect(startInstructions(value)).resolves.toMatchObject({
      status: 'refused',
      refusal: { code: 'sequence_unavailable' },
    });
  });
});
