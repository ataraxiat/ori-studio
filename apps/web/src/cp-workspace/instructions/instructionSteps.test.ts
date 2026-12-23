import { describe, expect, it } from 'vitest';
import {
  cranePlanJson,
  kabutoGuidedPlanJson,
  kabutoPlanJson,
  r069GuidedPlanJson,
} from './fixtures/planFixtures';
import { instructionSteps, planStepNumber } from './instructionSteps';
import { readPlan } from './readPlan';

describe('instructionSteps', () => {
  it('follows a guided collapse that has a working order with the step that numbers its areas', () => {
    for (const json of [kabutoGuidedPlanJson(), r069GuidedPlanJson()]) {
      const plan = readPlan(json);
      const steps = instructionSteps(plan);
      const collapseAt = plan.steps.findIndex((s) => s.kind.kind === 'guided_collapse');
      const [collapse, order] = steps.slice(-2);
      expect(collapse).toMatchObject({ kind: 'plan', planStep: collapseAt });
      expect(order).toMatchObject({ kind: 'order', planStep: collapseAt });
      expect(order!.number).toBe(collapse!.number! + 1);
    }
  });

  it('adds no step for a collapse an older build wrote, which has no order', () => {
    const plan = readPlan(cranePlanJson());
    expect(instructionSteps(plan).some((s) => s.kind === 'order')).toBe(false);
  });

  it('adds none to a plan with no collapse', () => {
    const plan = readPlan(kabutoPlanJson());
    expect(instructionSteps(plan).some((s) => s.kind === 'order')).toBe(false);
  });

  it('gives the collapse its own number, not its order step’s', () => {
    const plan = readPlan(kabutoGuidedPlanJson());
    const collapseAt = plan.steps.findIndex((s) => s.kind.kind === 'guided_collapse');
    const steps = instructionSteps(plan);
    expect(planStepNumber(plan, collapseAt)).toBe(steps.at(-2)!.number);
  });
});
