/**
 * The steps every output of a plan shows, in order, and how each numbers them.
 *
 * The plan replays one precrease operation per stretch of a line, so one
 * creasing step can be several plan steps. The folder makes it in one go,
 * so the dialog and the Diagram show it once: one step per creasing step,
 * then each plan step that is not a precrease (a base's folds, the collapse,
 * the moves). A turn-over is not numbered, as the Diagram draws it as a turn
 * between steps. A guided collapse with a working order is followed by one more
 * step, the picture that numbers its areas, because the Diagram keeps one
 * picture to a step.
 *
 * A sentence names a crease by the creasing step that made it
 * (`Part::Crease.made_by`). {@link creaseNumbering} turns that into the number
 * the same output gives the step, starting where the output's first step is
 * numbered: 1 in the dialog, and after the owner's own steps in a Diagram.
 *
 * Pure.
 */
import type { CreasingStep, Plan } from './planTypes';
import type { CreaseNumbering } from './stepWording';

export type InstructionStep =
  | {
      readonly kind: 'crease';
      readonly number: number;
      readonly creasing: CreasingStep;
      /** The plan steps that make it, one per stretch creased. */
      readonly planSteps: readonly number[];
    }
  | {
      readonly kind: 'plan';
      /** Null for a turn-over. */
      readonly number: number | null;
      readonly planStep: number;
    }
  | {
      /** The working order of the guided collapse at `planStep`, which comes just before it. */
      readonly kind: 'order';
      readonly number: number;
      readonly planStep: number;
    };

export function instructionSteps(plan: Pick<Plan, 'steps' | 'creasing'>): InstructionStep[] {
  const creasing = plan.creasing?.steps ?? [];
  const makers = new Map<number, number[]>();
  const rest: number[] = [];
  plan.steps.forEach((step, index) => {
    const id =
      step.kind.kind === 'precrease' && step.locating?.by === 'construction'
        ? step.locating.step
        : null;
    if (id !== null && creasing.some((c) => c.id === id)) {
      makers.set(id, [...(makers.get(id) ?? []), index]);
    } else {
      rest.push(index);
    }
  });
  const steps: InstructionStep[] = creasing.map((step, index) => ({
    kind: 'crease',
    number: index + 1,
    creasing: step,
    planSteps: makers.get(step.id) ?? [],
  }));
  let number = creasing.length;
  for (const planStep of rest) {
    const { kind } = plan.steps[planStep]!;
    const turn = kind.kind === 'turn_over';
    steps.push({ kind: 'plan', number: turn ? null : ++number, planStep });
    if (kind.kind === 'guided_collapse' && kind.order && kind.order.areas.length > 0) {
      steps.push({ kind: 'order', number: ++number, planStep });
    }
  }
  return steps;
}

/**
 * How an output whose first step is numbered `first` names the step that made
 * a crease: the creasing step's place in {@link instructionSteps}, moved on to
 * where the output starts.
 */
export function creaseNumbering(
  creasing: readonly Pick<CreasingStep, 'id'>[],
  first = 1
): CreaseNumbering {
  const place = new Map(creasing.map((step, index) => [step.id, index]));
  return (madeBy) => {
    const at = place.get(madeBy);
    if (at === undefined) throw new Error(`no creasing step ${madeBy}`);
    return first + at;
  };
}

/**
 * The number the dialog and the Diagram give the step that carries out plan
 * step `planStep` (an index into `plan.steps`): its crease's, or its own. Null
 * for a turn-over, and for an index the plan does not have.
 */
export function planStepNumber(
  plan: Pick<Plan, 'steps' | 'creasing'>,
  planStep: number
): number | null {
  const step = instructionSteps(plan).find((s) =>
    s.kind === 'crease'
      ? s.planSteps.includes(planStep)
      : s.kind === 'plan' && s.planStep === planStep
  );
  return step?.number ?? null;
}
