import { describe, expect, it, vi } from 'vitest';
import { DEFAULT_INSTRUCTION_LIMITS } from './instructionsPort';
import { fakePort, fakeSession, keptPlanAnswer, refusal, THREE_FORMS } from './fakeSessionPort';
import { runInstructions, type FormChoice, type InstructionsProgress } from './runInstructions';
import { kabutoPlanJson } from './fixtures/planFixtures';

const INPUT = { foldText: '{}', cpJson: '{}' };

function start(
  port: ReturnType<typeof fakePort> | ReturnType<typeof refusal>,
  extra: {
    signal?: AbortSignal;
    stopSignal?: AbortSignal;
    chooseForm?: () => Promise<FormChoice>;
    onTerminate?: () => void;
  } = {}
) {
  const progress: InstructionsProgress[] = [];
  const outcome = runInstructions({
    session: fakeSession(port, { onTerminate: extra.onTerminate }),
    input: INPUT,
    limits: DEFAULT_INSTRUCTION_LIMITS,
    chooseForm: extra.chooseForm ?? (async () => 'picked'),
    signal: extra.signal ?? new AbortController().signal,
    stopSignal: extra.stopSignal,
    onProgress: (p) => progress.push(p),
  });
  return { outcome, progress };
}

describe('runInstructions', () => {
  it('walks the stages in order and ends with the plan', async () => {
    const port = fakePort();
    const { outcome, progress } = start(port);
    const result = await outcome;
    expect(result.status).toBe('done');
    if (result.status !== 'done') return;
    expect(result.plan.status).toBe('move_by_move');
    expect(port.calls).toEqual(['forms', 'search', 'search', 'search', 'complete']);
    expect(progress.map((p) => p.stage)).toEqual([
      'opening',
      'choosing',
      'searching',
      'searching',
      'searching',
      'searching',
      'building',
    ]);
  });

  it('reports the states and time after every search slice', async () => {
    const { outcome, progress } = start(fakePort());
    await outcome;
    const slices = progress.filter((p) => p.stage === 'searching' && p.states > 0);
    expect(slices.map((p) => [p.states, p.elapsedMs])).toEqual([
      [4, 100],
      [9, 200],
      [10, 250],
    ]);
  });

  it('hands the forms to the choice and waits for it', async () => {
    const port = fakePort({ forms: THREE_FORMS });
    const seen = vi.fn();
    const { outcome } = start(port, {
      chooseForm: async () => {
        seen();
        return 'picked';
      },
    });
    await outcome;
    expect(seen).toHaveBeenCalledOnce();
  });

  it('ends cleanly when the owner cancels the choice', async () => {
    const port = fakePort({ forms: THREE_FORMS });
    const { outcome } = start(port, { chooseForm: async () => 'cancelled' });
    await expect(outcome).resolves.toEqual({ status: 'cancelled' });
    expect(port.calls).toEqual(['forms']);
  });

  it('on Stop calls stop and then complete, and searches no more', async () => {
    const stop = new AbortController();
    const port = fakePort({ onSearch: (i) => i === 1 && stop.abort() });
    const { outcome } = start(port, { stopSignal: stop.signal });
    const result = await outcome;
    expect(result.status).toBe('done');
    expect(port.calls).toEqual(['forms', 'search', 'search', 'stop', 'complete']);
  });

  it('on Cancel returns nothing, even when the port never answers', async () => {
    const cancel = new AbortController();
    const port = fakePort({ hang: 'search' });
    const { outcome } = start(port, { signal: cancel.signal });
    await vi.waitFor(() => expect(port.calls).toContain('search'));
    cancel.abort();
    await expect(outcome).resolves.toEqual({ status: 'cancelled' });
    expect(port.calls).not.toContain('complete');
  });

  it('on Cancel while building returns nothing', async () => {
    const cancel = new AbortController();
    const port = fakePort({ hang: 'complete' });
    const { outcome } = start(port, { signal: cancel.signal });
    await vi.waitFor(() => expect(port.calls).toContain('complete'));
    cancel.abort();
    await expect(outcome).resolves.toEqual({ status: 'cancelled' });
  });

  it('is cancelled at once when the signal is already aborted', async () => {
    const cancel = new AbortController();
    cancel.abort();
    const port = fakePort();
    const { outcome } = start(port, { signal: cancel.signal });
    await expect(outcome).resolves.toEqual({ status: 'cancelled' });
  });

  describe('a refusal ends the run with its words', () => {
    it('when the session will not open', async () => {
      const { outcome } = start(refusal('read_unassigned', 'A crease has no letter.'));
      await expect(outcome).resolves.toEqual({
        status: 'refused',
        stage: 'opening',
        code: 'read_unassigned',
        message: 'A crease has no letter.',
      });
    });

    it('when the forms are refused', async () => {
      const port = fakePort({ forms: refusal('import_no_order', 'No order fits.') });
      const { outcome } = start(port);
      await expect(outcome).resolves.toMatchObject({
        status: 'refused',
        stage: 'opening',
        code: 'import_no_order',
        message: 'No order fits.',
      });
    });

    it('when there is no finished form', async () => {
      const port = fakePort({
        forms: { count: { orders: 0, exact: true }, listed: 0, more: false },
      });
      const { outcome } = start(port);
      await expect(outcome).resolves.toMatchObject({ status: 'refused', code: 'no_finished_form' });
    });

    it('when the pick is refused', async () => {
      const { outcome } = start(fakePort({ forms: THREE_FORMS }), {
        chooseForm: async () => refusal('pick_failed', 'The order does not fit.'),
      });
      await expect(outcome).resolves.toEqual({
        status: 'refused',
        stage: 'choosing',
        code: 'pick_failed',
        message: 'The order does not fit.',
      });
    });

    it('when the session breaks in the search', async () => {
      const port = fakePort();
      port.search = async () => {
        throw Object.assign(new Error('The sequence worker stopped.'), { code: 'worker_sequence' });
      };
      const { outcome } = start(port);
      await expect(outcome).resolves.toEqual({
        status: 'refused',
        stage: 'searching',
        code: 'worker_sequence',
        message: 'The sequence worker stopped.',
      });
    });

    it('when the plan does not pass the boundary parse', async () => {
      const bad = kabutoPlanJson();
      bad.steps.find((s: Record<string, unknown>) => s.kind === 'turn_over')!.proof = 'guidance';
      const port = fakePort({ answer: { plan: bad, foldDraft: { steps: [] } } });
      const { outcome } = start(port);
      await expect(outcome).resolves.toMatchObject({
        status: 'refused',
        stage: 'building',
        code: 'plan_unreadable',
      });
    });
  });

  it('keeps a refused Fold draft beside the plan', async () => {
    const port = fakePort({
      answer: {
        plan: keptPlanAnswer().plan,
        foldDraftRefused: { step: 7, reason: 'the fold landed differently' },
      },
    });
    const result = await start(port).outcome;
    expect(result).toMatchObject({
      status: 'done',
      foldDraft: { refused: { step: 7, reason: 'the fold landed differently' } },
    });
  });
});
