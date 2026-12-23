import { describe, expect, it, vi } from 'vitest';
import i18n from '../../i18n';
import { instructionsVerbs, type InstructionsVerbCallbacks } from './instructionsActions';
import { recordOf, type InstructionsRecord } from './instructionsRecord';
import type { InstructionsRun } from './instructionsRuns';
import { readPlan } from './readPlan';
import { cranePlanJson, kabutoPlanJson } from './fixtures/planFixtures';

const SQUARE = { shape: { kind: 'square' }, startSide: 'front' } as const;

const t = i18n.t.bind(i18n);
const BUILD = { planVersion: 1, toolVersion: '0.14.0', engineVersion: 10, moveSearch: true };

function callbacks(): InstructionsVerbCallbacks {
  return { make: vi.fn(), stop: vi.fn(), cancel: vi.fn(), build: vi.fn() };
}

const run = (over: Partial<InstructionsRun> = {}): InstructionsRun => ({
  runId: 1,
  startedAt: 0,
  stage: 'searching',
  states: 0,
  elapsedMs: 0,
  stopping: false,
  ...over,
});

function record(json = kabutoPlanJson()): InstructionsRecord {
  return recordOf({ plan: readPlan(json), foldDraft: { paper: SQUARE, steps: [] } }, 'rev', BUILD);
}

describe('instructionsVerbs', () => {
  it('offers Make instructions first, and Make again once there is a plan', () => {
    expect(
      instructionsVerbs(t, { run: null, record: null, building: null }, callbacks()).make.label
    ).toBe('Make instructions');
    expect(
      instructionsVerbs(t, { run: null, record: record(), building: null }, callbacks()).make.label
    ).toBe('Make again');
  });

  it('offers Stop only during the search, and Cancel at every stage of a run', () => {
    for (const stage of ['opening', 'choosing', 'searching', 'building'] as const) {
      const verbs = instructionsVerbs(
        t,
        { run: run({ stage }), record: null, building: null },
        callbacks()
      );
      expect(verbs.stop !== null).toBe(stage === 'searching');
      expect(verbs.cancel).not.toBeNull();
      expect(verbs.make.disabled).toBe(true);
    }
    const idle = instructionsVerbs(t, { run: null, record: null, building: null }, callbacks());
    expect(idle.stop).toBeNull();
    expect(idle.cancel).toBeNull();
  });

  it('says Stopping once Stop is pressed, and cannot be pressed twice', () => {
    const verbs = instructionsVerbs(
      t,
      { run: run({ stopping: true }), record: null, building: null },
      callbacks()
    );
    expect(verbs.stop).toMatchObject({ label: 'Stopping…', disabled: true });
  });

  it('runs the callbacks', () => {
    const on = callbacks();
    const verbs = instructionsVerbs(t, { run: run(), record: null, building: null }, on);
    verbs.stop!.run();
    verbs.cancel!.run();
    expect(on.stop).toHaveBeenCalledOnce();
    expect(on.cancel).toHaveBeenCalledOnce();
  });

  it('offers the three outputs of a plan, and none during a run', () => {
    const on = callbacks();
    const verbs = instructionsVerbs(t, { run: null, record: record(), building: null }, on);
    expect(verbs.outputs.map((v) => [v.id, v.disabled])).toEqual([
      ['cards', false],
      ['fold-sequence', false],
      ['diagram', false],
    ]);
    verbs.outputs[1]!.run();
    expect(on.build).toHaveBeenCalledWith('fold-sequence');
    const during = instructionsVerbs(t, { run: run(), record: record(), building: null }, on);
    expect(during.outputs).toEqual([]);
  });

  it('holds the other outputs while one is being built', () => {
    const verbs = instructionsVerbs(
      t,
      { run: null, record: record(), building: 'diagram' },
      callbacks()
    );
    expect(verbs.outputs.every((v) => v.disabled)).toBe(true);
  });

  it('disables the Fold sequence and the Diagram when the draft was refused, and says why', () => {
    const refused: InstructionsRecord = {
      ...record(),
      foldDraft: { refused: { step: 4, reason: 'the fold landed differently' } },
    };
    const verbs = instructionsVerbs(t, { run: null, record: refused, building: null }, callbacks());
    const [cards, fold, diagram] = verbs.outputs;
    expect(cards!.disabled).toBe(false);
    for (const verb of [fold!, diagram!]) {
      expect(verb.disabled).toBe(true);
      // Plan step 4 is a pinch of the kabuto's third crease.
      expect(verb.hint).toContain('Step 3');
      expect(verb.hint).toContain('the fold landed differently');
    }
  });

  it('builds nothing from a failed plan', () => {
    const failed: InstructionsRecord = {
      ...record(cranePlanJson()),
      plan: { ...record(cranePlanJson()).plan, status: 'failed' },
    };
    const verbs = instructionsVerbs(t, { run: null, record: failed, building: null }, callbacks());
    expect(verbs.outputs.every((v) => v.disabled)).toBe(true);
  });
});
