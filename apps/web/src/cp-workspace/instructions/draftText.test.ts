import { describe, expect, it } from 'vitest';
import { creasingStepText, draftText, planStepText } from './draftText';
import { readPlan } from './readPlan';
import { planNumbering } from './stepWording';
import { cranePlanJson, kabutoPlanJson, labelledKabutoPlanJson } from './fixtures/planFixtures';

describe('draftText', () => {
  it('writes the sentence alone when the step is exact', () => {
    expect(draftText({ sentence: 'Fold the bottom edge onto the top edge.', label: null })).toBe(
      'Fold the bottom edge onto the top edge.'
    );
  });

  it('puts the label after the sentence', () => {
    expect(draftText({ sentence: 'Fold it.', label: 'By eye' })).toBe('Fold it. (By eye)');
  });

  it('writes the label alone for a step with no sentence', () => {
    expect(draftText({ sentence: null, label: 'By eye' })).toBe('By eye');
  });
});

describe('every labelled step gives text that contains its label', () => {
  const plan = readPlan(labelledKabutoPlanJson());
  const labelled = plan.steps.filter((step) => step.label !== null);

  it('has the two labels the fixture was built with', () => {
    expect(labelled).toHaveLength(2);
  });

  it.each(labelled.map((step, i) => [i, step] as const))('plan step %s', (_i, step) => {
    expect(planStepText(step, planNumbering)).toContain(step.label!);
  });

  it('keeps the plan step label when other words say the step', () => {
    for (const step of labelled) {
      expect(planStepText(step, planNumbering, 'Fold the paper in half.')).toBe(
        `Fold the paper in half. (${step.label})`
      );
    }
  });

  it('gives creasing steps their label too', () => {
    const labels = plan.creasing!.steps.map((step) =>
      creasingStepText(plan.creasing!, step, planNumbering)
    );
    expect(labels.filter((text) => text.includes('By eye'))).toHaveLength(1);
    expect(
      labels.filter((text) => text.includes("Approximate: about 3.2% of the paper's side off"))
    ).toHaveLength(1);
  });

  it('adds nothing to a step that is exact', () => {
    const exact = readPlan(kabutoPlanJson());
    for (const step of exact.steps.filter((s) => s.kind.kind === 'precrease')) {
      expect(planStepText(step, planNumbering)).not.toMatch(/Approximate|By eye/);
    }
  });

  it('is the same for a plan that has no labelled step at all', () => {
    const crane = readPlan(cranePlanJson());
    expect(crane.steps.every((step) => step.label === null)).toBe(true);
    for (const step of crane.creasing!.steps) {
      expect(creasingStepText(crane.creasing!, step, planNumbering)).toMatch(/^[A-Z].*\.$/);
    }
  });
});
