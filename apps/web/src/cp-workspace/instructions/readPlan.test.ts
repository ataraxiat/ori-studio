import { describe, expect, it } from 'vitest';
import { PlanReadError, readFoldDraft, readPlan, writePlan } from './readPlan';
import {
  cranePlanJson,
  frogLilyPlanJson,
  kabutoPlanJson,
  labelledKabutoPlanJson,
} from './fixtures/planFixtures';

// eslint-disable-next-line @typescript-eslint/no-explicit-any
type Json = Record<string, any>;

describe('readPlan', () => {
  it.each([
    ['kabuto', kabutoPlanJson, 'move_by_move'],
    ['crane', cranePlanJson, 'collapse_only'],
    ['frog-lily', frogLilyPlanJson, 'collapse_then_moves'],
  ])('reads the real %s plan', (_name, load, status) => {
    const json = load();
    const plan = readPlan(json);
    expect(plan.status).toBe(status);
    expect(plan.steps).toHaveLength(json.steps.length);
    expect(plan.summary.final_proof).toBe('passed');
  });

  it('keeps an operation as the JSON the sequencer wrote', () => {
    const json = kabutoPlanJson();
    const plan = readPlan(json);
    expect(plan.steps[0]!.op).toEqual(json.steps[0].op);
  });

  it('reads the labelled kabuto and keeps each step label', () => {
    const plan = readPlan(labelledKabutoPlanJson());
    const labels = plan.steps.map((s) => s.label).filter((l) => l !== null);
    expect(labels).toEqual(["Approximate: about 3.2% of the paper's side off", 'By eye']);
    const byEye = plan.steps.find((s) => s.label === 'By eye')!;
    expect(byEye.kind).toEqual({ kind: 'precrease', exact: false });
    expect(byEye.proof).toBe('judgement');
  });

  const broken: [string, (plan: Json) => void, RegExp, (() => Json)?][] = [
    [
      'a collapse that claims it was replayed',
      (plan) => {
        plan.steps.find((s: Json) => s.kind === 'guided_collapse').proof = 'replayed';
      },
      /carries the proof guidance/,
      cranePlanJson,
    ],
    [
      'a precrease that says it is exact while its locating is by eye',
      (plan) => {
        const step = plan.steps[0];
        step.locating.how = { kind: 'by_eye' };
        step.label = 'By eye';
      },
      /cannot carry this operation or locating/,
    ],
    [
      'an approximate step with no label',
      (plan) => {
        const step = plan.steps[0];
        step.exact = false;
        step.proof = 'judgement';
        step.locating.how = {
          kind: 'approximate',
          construction: step.locating.how.construction,
          error_percent: 2,
        };
      },
      /is labelled null, but its locating earns/,
    ],
    [
      'a label that is not what the locating earns',
      (plan) => {
        plan.steps[0].label = 'By eye';
      },
      /is labelled "By eye", but its locating earns null/,
    ],
    [
      'a move whose operation is another family',
      (plan) => {
        const move = plan.steps.find((s: Json) => s.kind === 'move');
        move.family = move.family === 'valley' ? 'mountain' : 'valley';
      },
      /cannot carry this operation/,
    ],
    [
      'a turn-over that carries a fold',
      (plan) => {
        const turn = plan.steps.find((s: Json) => s.kind === 'turn_over');
        turn.op = plan.steps.find((s: Json) => s.kind === 'move').op;
      },
      /cannot carry this operation/,
    ],
    [
      'a construction with the wrong number of references',
      (plan) => {
        plan.steps[0].locating.how.construction.inputs.pop();
      },
      /takes 2 references/,
    ],
    [
      'a plan version this build does not read',
      (plan) => {
        plan.version = 2;
      },
      /plan version 1, not 2/,
    ],
    [
      'a step list that is not a list',
      (plan) => {
        plan.steps = { 0: 'a' };
      },
      /plan.steps: must be a list/,
    ],
  ];

  it.each(broken)('refuses %s', (_name, breakIt, message, load = kabutoPlanJson) => {
    const plan = load();
    breakIt(plan);
    expect(() => readPlan(plan)).toThrow(PlanReadError);
    expect(() => readPlan(plan)).toThrow(message);
  });

  it('names the path of the first thing wrong', () => {
    const plan = kabutoPlanJson();
    plan.steps[3].before.faces = 'many';
    expect(() => readPlan(plan)).toThrow('plan.steps[3].before.faces: must be a number');
  });

  it('refuses something that is not a plan at all', () => {
    expect(() => readPlan(null)).toThrow(PlanReadError);
    expect(() => readPlan('plan')).toThrow(PlanReadError);
  });
});

describe('writePlan', () => {
  it.each([
    ['kabuto', kabutoPlanJson],
    ['crane', cranePlanJson],
    ['frog-lily', frogLilyPlanJson],
    ['labelled kabuto', labelledKabutoPlanJson],
  ])('writes the %s plan so that reading it again gives the same plan', (_name, load) => {
    const plan = readPlan(load());
    expect(readPlan(JSON.parse(JSON.stringify(writePlan(plan))))).toEqual(plan);
  });
});

describe('readFoldDraft', () => {
  const plan = readPlan(kabutoPlanJson());
  const op = { kind: 'valley', line: {} };
  const paper = { shape: { kind: 'square' }, startSide: 'front' };

  it('reads the steps and the plan step each carries out', () => {
    const draft = readFoldDraft(
      {
        paper,
        steps: [
          { planStep: 0, op },
          { planStep: 5, op },
        ],
      },
      plan
    );
    expect(draft.steps.map((s) => s.planStep)).toEqual([0, 5]);
    expect(draft.steps[0]!.op.kind).toBe('valley');
  });

  it('reads the paper the draft was replayed on and each step’s choices', () => {
    const draft = readFoldDraft(
      {
        paper: {
          shape: {
            kind: 'polygon',
            points: [
              [0, 0],
              [1, 0],
              [0.5, 1],
            ],
          },
          startSide: 'back',
        },
        steps: [
          { planStep: 0, op },
          { planStep: 1, op, choices: { layers: [2] } },
        ],
      },
      plan
    );
    expect(draft.paper).toEqual({
      shape: {
        kind: 'polygon',
        points: [
          [0, 0],
          [1, 0],
          [0.5, 1],
        ],
      },
      startSide: 'back',
    });
    expect(draft.steps[0]).not.toHaveProperty('choices');
    expect(draft.steps[1]!.choices).toEqual({ layers: [2] });
  });

  it('refuses a draft with no paper, or a paper on no side', () => {
    expect(() => readFoldDraft({ steps: [] }, plan)).toThrow(/foldDraft.paper/);
    expect(() =>
      readFoldDraft({ paper: { shape: { kind: 'square' }, startSide: 'up' }, steps: [] }, plan)
    ).toThrow(/startSide/);
  });

  it('refuses a step that names no plan step, or runs out of plan order', () => {
    expect(() => readFoldDraft({ paper, steps: [{ planStep: 999, op }] }, plan)).toThrow(
      /names a step/
    );
    expect(() =>
      readFoldDraft(
        {
          paper,
          steps: [
            { planStep: 4, op },
            { planStep: 2, op },
          ],
        },
        plan
      )
    ).toThrow(/out of plan order/);
  });

  it('refuses an op with no kind', () => {
    expect(() => readFoldDraft({ paper, steps: [{ planStep: 0, op: {} }] }, plan)).toThrow(
      /op.kind/
    );
  });
});
