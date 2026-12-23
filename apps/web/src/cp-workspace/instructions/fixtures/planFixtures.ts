/**
 * Real plans from the sequencer (`artifacts/cp-instructions/decision-round-0b`),
 * one per plan status, and a labelled variant of the kabuto's. Read as JSON,
 * never typed: a test passes them through `readPlan`, as the session's answer is.
 */
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

// eslint-disable-next-line @typescript-eslint/no-explicit-any
type Json = Record<string, any>;

function load(name: string): Json {
  return JSON.parse(readFileSync(join(import.meta.dirname, `${name}.plan.json`), 'utf8'));
}

export const kabutoPlanJson = (): Json => load('kabuto');
export const cranePlanJson = (): Json => load('crane');
export const frogLilyPlanJson = (): Json => load('frog-lily');

/**
 * Guided-collapse-only plans (spec 8.4) from this build's sequencer without
 * the move search, the first listed order of each: `cargo run --release -p
 * oristudio-sequence --no-default-features --bin cp-instructions-report --
 * --set tests/fixtures/flat-folder/kabuto.fold
 * tests/fixtures/flat-folder/r069-s07.fold --orders 2 --no-pictures`. The
 * r069-s07 plan has five creases located by eye.
 */
export const kabutoGuidedPlanJson = (): Json => load('kabuto-guided');

/**
 * The crane as move-by-move mode plans it (plan row 48): its order 4, a bird
 * base and then named moves, from `cp-instructions-report --set crane` with
 * the move search. The `crane` and `frog-lily` fixtures above are older plans
 * whose precreases are replayed in stretches (row 46).
 */
export const craneBirdPlanJson = (): Json => load('crane-bird');
export const r069GuidedPlanJson = (): Json => load('r069-s07-guided');

/** Every plan fixture, by name. */
export function planFixtures(): Record<string, Json> {
  const names = readdirSync(import.meta.dirname)
    .filter((file) => file.endsWith('.plan.json'))
    .map((file) => file.slice(0, -'.plan.json'.length));
  return Object.fromEntries(names.map((name) => [name, load(name)]));
}

/**
 * The words the sequencer gives each fixture's steps, written by
 * `crates/oristudio-sequence/tests/sentences.rs` (`UPDATE_PLAN_SENTENCES=1`).
 */
export function storedSentences(): Record<string, Json> {
  return JSON.parse(readFileSync(join(import.meta.dirname, 'sentences.json'), 'utf8'));
}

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
