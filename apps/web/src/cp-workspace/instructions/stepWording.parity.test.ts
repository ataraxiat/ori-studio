import { describe, expect, it } from 'vitest';
import { planFixtures, storedSentences } from './fixtures/planFixtures';
import type { Plan } from './planTypes';
import { readPlan } from './readPlan';
import {
  creasingInstruction,
  descriptionSentence,
  howLabel,
  planNumbering,
  stepSentences,
} from './stepWording';

function words(plan: Plan) {
  const creasing = plan.creasing;
  return {
    creasing: (creasing?.steps ?? []).map((step) => ({
      id: step.id,
      instruction: creasingInstruction(creasing!, step, planNumbering),
      description: step.description ? descriptionSentence(step.description, planNumbering) : null,
      label: howLabel(step.how),
    })),
    steps: plan.steps.map((step) => ({
      sentences: stepSentences(step, planNumbering),
      label: step.label,
    })),
  };
}

describe('the step words agree with the sequencer', () => {
  const stored = storedSentences();

  it('has stored words for every plan fixture', () => {
    expect(Object.keys(stored).sort()).toEqual(Object.keys(planFixtures()).sort());
  });

  it.each(Object.entries(planFixtures()))('words %s as the sequencer does', (name, json) => {
    expect(words(readPlan(json))).toEqual(stored[name]);
  });
});
