/**
 * Real plans from the sequencer (`artifacts/cp-instructions/decision-round-0b`),
 * one per plan status, and a labelled variant of the kabuto's. Read as JSON,
 * never typed: a test passes them through `readPlan`, as the session's answer is.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

// eslint-disable-next-line @typescript-eslint/no-explicit-any
type Json = Record<string, any>;

function load(name: string): Json {
  return JSON.parse(readFileSync(join(import.meta.dirname, `${name}.plan.json`), 'utf8'));
}

export const kabutoPlanJson = (): Json => load('kabuto');
export const cranePlanJson = (): Json => load('crane');
export const frogLilyPlanJson = (): Json => load('frog-lily');

export const APPROXIMATE_PERCENT = 3.25;

/**
 * The kabuto's plan with its first creasing step located approximately and its
 * second by eye, in the plan steps and the creasing plan alike, each plan
 * step's `exact` flag and `label` kept as `Step::new` requires.
 */
export function labelledKabutoPlanJson(): Json {
  const plan = kabutoPlanJson();
  const relocate = (id: number, how: Json) => {
    const creasing = plan.creasing.steps.find((s: Json) => s.id === id);
    creasing.how = how;
    const label =
      how.kind === 'approximate'
        ? `Approximate: about ${how.error_percent === 3.25 ? '3.2' : how.error_percent}% of the paper's side off`
        : 'By eye';
    for (const step of plan.steps) {
      if (step.kind !== 'precrease' || step.locating?.step !== id) continue;
      step.exact = false;
      step.proof = 'judgement';
      step.locating.how = how;
      step.label = label;
    }
  };
  const first = plan.creasing.steps[0].how;
  relocate(1, { kind: 'approximate', construction: first.construction, error_percent: APPROXIMATE_PERCENT });
  relocate(2, { kind: 'by_eye' });
  return plan;
}
