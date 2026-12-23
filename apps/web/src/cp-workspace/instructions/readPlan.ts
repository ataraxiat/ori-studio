/**
 * The boundary parse of the sequencer's JSON: a plan and a Fold draft become
 * the types in `planTypes.ts`, or the read refuses with the path of the first
 * thing that is wrong.
 *
 * It refuses what the Rust side refuses when it deserializes a plan
 * (`Step::new`, `StepWire::try_from`, `Construction::new`): a step whose proof
 * is not the one its kind allows, whose operation is not one its kind can be,
 * whose precrease exactness disagrees with its locating, or whose label is not
 * what its locating earns. A stored plan therefore cannot say a collapse was
 * replayed, a move was a guess, or an approximate line was exact.
 *
 * Nothing inside the app re-validates after this.
 */
import type {
  Construction,
  CreaseRef,
  CreasingPlan,
  CreasingStep,
  Description,
  FoldDraft,
  FoldDraftStep,
  How,
  JudgementFold,
  KnownBase,
  Locating,
  Made,
  Mark,
  MoveFamily,
  Part,
  Plan,
  PlanOp,
  PlanOpTag,
  PlanStatus,
  Point,
  Proof,
  Reference,
  Refusal,
  Segment,
  StartSide,
  StateRef,
  Step,
  StepKind,
  Stop,
  StopReason,
  Summary,
  WorkingArea,
  WorkingOrder,
} from './planTypes';
import { howLabel, locatingIsExact, locatingLabel } from './stepWording';

/** The plan format this build reads: `PLAN_VERSION` in `plan.rs`. */
export const SUPPORTED_PLAN_VERSION = 1;

export class PlanReadError extends Error {
  readonly code = 'plan_unreadable';
  readonly path: string;

  constructor(path: string, reason: string) {
    super(`${path}: ${reason}`);
    this.name = 'PlanReadError';
    this.path = path;
  }
}

type Json = Record<string, unknown>;

function fail(path: string, reason: string): never {
  throw new PlanReadError(path, reason);
}

function record(value: unknown, path: string): Json {
  if (value === null || typeof value !== 'object' || Array.isArray(value)) {
    return fail(path, 'must be an object');
  }
  return value as Json;
}

function list(value: unknown, path: string): unknown[] {
  return Array.isArray(value) ? value : fail(path, 'must be a list');
}

function text(value: unknown, path: string): string {
  return typeof value === 'string' ? value : fail(path, 'must be text');
}

function num(value: unknown, path: string): number {
  return typeof value === 'number' && Number.isFinite(value)
    ? value
    : fail(path, 'must be a number');
}

function count(value: unknown, path: string): number {
  const n = num(value, path);
  return Number.isInteger(n) && n >= 0 ? n : fail(path, 'must be a whole number');
}

function bool(value: unknown, path: string): boolean {
  return typeof value === 'boolean' ? value : fail(path, 'must be true or false');
}

function oneOf<T extends string>(value: unknown, allowed: readonly T[], path: string): T {
  return typeof value === 'string' && (allowed as readonly string[]).includes(value)
    ? (value as T)
    : fail(path, `must be one of ${allowed.join(', ')}`);
}

function optional<T>(
  source: Json,
  key: string,
  path: string,
  read: (value: unknown, path: string) => T
): T | null {
  const value = source[key];
  return value === undefined || value === null ? null : read(value, `${path}.${key}`);
}

function point(value: unknown, path: string): Point {
  const items = list(value, path);
  if (items.length !== 2) return fail(path, 'must be two numbers');
  return [num(items[0], `${path}[0]`), num(items[1], `${path}[1]`)];
}

function segment(value: unknown, path: string): Segment {
  const items = list(value, path);
  if (items.length !== 2) return fail(path, 'must be two points');
  return [point(items[0], `${path}[0]`), point(items[1], `${path}[1]`)];
}

function counts(value: unknown, path: string): number[] {
  return list(value, path).map((item, i) => count(item, `${path}[${i}]`));
}

const START_SIDES = ['front', 'back'] as const;
const PLAN_STATUSES = [
  'move_by_move',
  'collapse_then_moves',
  'collapse_only',
  'failed',
] as const satisfies readonly PlanStatus[];
const PROOFS = ['replayed', 'guidance', 'judgement'] as const satisfies readonly Proof[];
const BASES = [
  'kite',
  'blintz',
  'preliminary',
  'waterbomb',
  'fish',
  'bird',
  'frog',
] as const satisfies readonly KnownBase[];
const FAMILIES = [
  'valley',
  'mountain',
  'inside_reverse',
  'outside_reverse',
  'petal',
  'squash',
  'rabbit_ear',
  'swivel',
  'crimp',
  'tuck',
  'open_sink',
  'closed_sink',
] as const satisfies readonly MoveFamily[];
const OP_TAGS = [
  'fold',
  'precrease',
  'turn_over',
  'rotate',
  'reverse',
  'crimp',
  'tuck',
  'sink',
  'squash',
  'petal',
  'rabbit_ear',
  'collapse',
] as const satisfies readonly PlanOpTag[];
const STOP_REASONS = [
  'complete',
  'exhausted',
  'state_limit',
  'time_limit',
  'no_finished_form',
  'final_proof_failed',
  'stopped',
] as const satisfies readonly StopReason[];

function part(value: unknown, path: string): Part {
  const source = record(value, path);
  switch (source.kind) {
    case 'edge':
      return {
        kind: 'edge',
        side: optional(source, 'side', path, (v, p) =>
          oneOf(v, ['left', 'right', 'bottom', 'top'], p)
        ),
        segment: segment(source.segment, `${path}.segment`),
      };
    case 'corner':
      return {
        kind: 'corner',
        corner: optional(source, 'corner', path, (v, p) => oneOf(v, ['sw', 'se', 'nw', 'ne'], p)),
        at: point(source.at, `${path}.at`),
      };
    case 'crease':
      return {
        kind: 'crease',
        made_by: optional(source, 'made_by', path, count),
        segment: segment(source.segment, `${path}.segment`),
      };
    case 'point':
      return {
        kind: 'point',
        letter: count(source.letter, `${path}.letter`),
        at: point(source.at, `${path}.at`),
      };
    case 'flap':
      return { kind: 'flap', at: point(source.at, `${path}.at`) };
    default:
      return fail(`${path}.kind`, 'is not a known part');
  }
}

const isLine = (p: Part) => p.kind === 'edge' || p.kind === 'crease';
const isPoint = (p: Part) => p.kind === 'corner' || p.kind === 'point';

/** The part kinds each axiom takes, in its own slot order (`slots` in `model.rs`). */
const AXIOM_SLOTS: Record<number, readonly ('point' | 'line')[]> = {
  1: ['point', 'point'],
  2: ['point', 'point'],
  3: ['line', 'line'],
  4: ['point', 'line'],
  5: ['point', 'point', 'line'],
  6: ['point', 'line', 'point', 'line'],
  7: ['point', 'line', 'line'],
};

function construction(value: unknown, path: string): Construction {
  const source = record(value, path);
  const axiom = count(source.axiom, `${path}.axiom`);
  const slots = AXIOM_SLOTS[axiom];
  if (!slots) return fail(`${path}.axiom`, `there is no axiom O${axiom}`);
  const inputs = list(source.inputs, `${path}.inputs`).map((item, i) =>
    part(item, `${path}.inputs[${i}]`)
  );
  if (inputs.length !== slots.length) {
    return fail(`${path}.inputs`, `axiom O${axiom} takes ${slots.length} references`);
  }
  slots.forEach((slot, i) => {
    const fits = slot === 'point' ? isPoint(inputs[i]!) : isLine(inputs[i]!);
    if (!fits) fail(`${path}.inputs[${i}]`, `is the wrong kind of part for axiom O${axiom}`);
  });
  return {
    axiom,
    inputs,
    root: source.root === undefined ? 0 : count(source.root, `${path}.root`),
  };
}

function how(value: unknown, path: string): How {
  const source = record(value, path);
  switch (source.kind) {
    case 'exact':
      return {
        kind: 'exact',
        construction: construction(source.construction, `${path}.construction`),
      };
    case 'press':
      return { kind: 'press', along: part(source.along, `${path}.along`) };
    case 'approximate':
      return {
        kind: 'approximate',
        construction: construction(source.construction, `${path}.construction`),
        error_percent: num(source.error_percent, `${path}.error_percent`),
      };
    case 'by_eye':
      return { kind: 'by_eye' };
    default:
      return fail(`${path}.kind`, 'is not a known way of locating a crease');
  }
}

function locating(value: unknown, path: string): Locating {
  const source = record(value, path);
  switch (source.by) {
    case 'existing':
      return { by: 'existing', part: part(source.part, `${path}.part`) };
    case 'construction':
      return {
        by: 'construction',
        how: how(source.how, `${path}.how`),
        step: optional(source, 'step', path, count),
      };
    default:
      return fail(`${path}.by`, 'is not a known locating');
  }
}

function stateRef(value: unknown, path: string): StateRef {
  const source = record(value, path);
  return {
    digest: text(source.digest, `${path}.digest`),
    mountains: count(source.mountains, `${path}.mountains`),
    valleys: count(source.valleys, `${path}.valleys`),
    faces: count(source.faces, `${path}.faces`),
  };
}

function creaseRef(value: unknown, path: string): CreaseRef {
  const source = record(value, path);
  return {
    from: point(source.from, `${path}.from`),
    to: point(source.to, `${path}.to`),
    change: oneOf(source.change, ['made', 'reversed', 'opened', 'restored'], `${path}.change`),
  };
}

function reference(value: unknown, path: string): Reference {
  const source = record(value, path);
  return {
    kind: oneOf(source.kind, ['edge', 'corner', 'crease', 'point', 'flap'], `${path}.kind`),
    name: text(source.name, `${path}.name`),
  };
}

/** The sentence a working order must carry (`SUGGESTED_ORDER` in `guided.rs`). */
export const SUGGESTED_ORDER =
  'Suggested order. The areas fold together, so expect to move between them.';

function sheetSegment(value: unknown, path: string) {
  const source = record(value, path);
  return { a: point(source.a, `${path}.a`), b: point(source.b, `${path}.b`) };
}

/** What `WorkingOrder::check` requires: the note, and mirror pairs that name each other side by side. */
function workingOrder(value: unknown, path: string): WorkingOrder {
  const source = record(value, path);
  const note = text(source.note, `${path}.note`);
  if (note !== SUGGESTED_ORDER) return fail(`${path}.note`, 'is not the suggested-order sentence');
  const areas = list(source.areas, `${path}.areas`).map((item, i): WorkingArea => {
    const area = record(item, `${path}.areas[${i}]`);
    const at = `${path}.areas[${i}]`;
    return {
      vertex: point(area.vertex, `${at}.vertex`),
      mirror: optional(area, 'mirror', at, count),
      reach: optional(area, 'reach', at, count),
      creases: list(area.creases, `${at}.creases`).map((c, k) =>
        sheetSegment(c, `${at}.creases[${k}]`)
      ),
    };
  });
  areas.forEach((area, i) => {
    if (area.mirror === null) return;
    const partner = areas[area.mirror];
    if (!partner) fail(`${path}.areas[${i}].mirror`, 'names an area that is not there');
    else if (partner.mirror !== i || Math.abs(area.mirror - i) !== 1) {
      fail(`${path}.areas[${i}].mirror`, 'is not a mirror pair that names each other side by side');
    }
  });
  return { note, areas };
}

function stepKind(source: Json, path: string): StepKind {
  switch (source.kind) {
    case 'precrease':
      return { kind: 'precrease', exact: bool(source.exact, `${path}.exact`) };
    case 'base':
      return { kind: 'base', base: oneOf(source.base, BASES, `${path}.base`) };
    case 'guided_collapse':
      return {
        kind: 'guided_collapse',
        order: optional(source, 'order', path, workingOrder),
      };
    case 'move':
      return { kind: 'move', family: oneOf(source.family, FAMILIES, `${path}.family`) };
    case 'turn_over':
      return { kind: 'turn_over' };
    case 'repeat':
      return {
        kind: 'repeat',
        of: count(source.of, `${path}.of`),
        copies: count(source.copies, `${path}.copies`),
      };
    default:
      return fail(`${path}.kind`, 'is not a known step kind');
  }
}

/** The only proof a kind of step can carry (`StepKind::proof`). */
export function proofOf(kind: StepKind): Proof {
  if (kind.kind === 'precrease' && !kind.exact) return 'judgement';
  if (kind.kind === 'guided_collapse') return 'guidance';
  return 'replayed';
}

/** The named move an operation is (`PlanOp::family`); none for a precrease, a change of view or a collapse. */
export function opFamily(op: PlanOp): MoveFamily | null {
  switch (op.op) {
    case 'precrease':
    case 'turn_over':
    case 'rotate':
    case 'collapse':
      return null;
    case 'fold':
      return op.direction === 'valley' ? 'valley' : op.direction === 'mountain' ? 'mountain' : null;
    case 'reverse':
      return op.kind === 'inside'
        ? 'inside_reverse'
        : op.kind === 'outside'
          ? 'outside_reverse'
          : null;
    case 'crimp':
      return 'crimp';
    case 'tuck':
      return 'tuck';
    case 'sink':
      return op.kind === 'open' ? 'open_sink' : op.kind === 'closed' ? 'closed_sink' : null;
    case 'squash':
      return 'squash';
    case 'petal':
      return 'petal';
    case 'rabbit_ear':
      return 'rabbit_ear';
  }
}

function kindAllowsOp(kind: StepKind, op: PlanOp, found: Locating | null): boolean {
  switch (kind.kind) {
    case 'precrease':
      return op.op === 'precrease' && found !== null && locatingIsExact(found) === kind.exact;
    case 'guided_collapse':
      return op.op === 'collapse';
    case 'turn_over':
      return op.op === 'turn_over';
    case 'move':
      return opFamily(op) === kind.family;
    case 'repeat':
      return opFamily(op) !== null;
    case 'base':
      return true;
  }
}

function planOp(value: unknown, path: string): PlanOp {
  const source = record(value, path);
  oneOf(source.op, OP_TAGS, `${path}.op`);
  return source as PlanOp;
}

function step(value: unknown, path: string): Step {
  const source = record(value, path);
  const kind = stepKind(source, path);
  const proof = oneOf(source.proof, PROOFS, `${path}.proof`);
  const allowed = proofOf(kind);
  if (proof !== allowed) {
    return fail(`${path}.proof`, `a ${kind.kind} step carries the proof ${allowed}, not ${proof}`);
  }
  const found = optional(source, 'locating', path, locating);
  const earned = locatingLabel(found);
  const label = optional(source, 'label', path, text);
  if (label !== earned) {
    return fail(
      `${path}.label`,
      `the step is labelled ${JSON.stringify(label)}, but its locating earns ${JSON.stringify(earned)}`
    );
  }
  const op = planOp(source.op, `${path}.op`);
  if (!kindAllowsOp(kind, op, found)) {
    return fail(path, `a ${kind.kind} step cannot carry this operation or locating`);
  }
  return {
    kind,
    proof,
    op,
    before: stateRef(source.before, `${path}.before`),
    after: stateRef(source.after, `${path}.after`),
    creases: list(source.creases, `${path}.creases`).map((c, i) =>
      creaseRef(c, `${path}.creases[${i}]`)
    ),
    references: list(source.references, `${path}.references`).map((r, i) =>
      reference(r, `${path}.references[${i}]`)
    ),
    locating: found,
    label,
  };
}

function made(value: unknown, path: string): Made {
  const source = record(value, path);
  if (source.kind === 'whole') return { kind: 'whole' };
  if (source.kind === 'pinches') {
    return {
      kind: 'pinches',
      spans: list(source.spans, `${path}.spans`).map((s, i) => segment(s, `${path}.spans[${i}]`)),
    };
  }
  return fail(`${path}.kind`, 'is not a known extent');
}

function description(value: unknown, path: string): Description {
  const source = record(value, path);
  if (source.kind !== 'fraction') return fail(`${path}.kind`, 'is not a known description');
  return {
    kind: 'fraction',
    numerator: count(source.numerator, `${path}.numerator`),
    denominator: count(source.denominator, `${path}.denominator`),
    edge: part(source.edge, `${path}.edge`),
    from: part(source.from, `${path}.from`),
  };
}

function creasingStep(value: unknown, path: string): CreasingStep {
  const source = record(value, path);
  const line = record(source.line, `${path}.line`);
  return {
    id: count(source.id, `${path}.id`),
    role: oneOf(source.role, ['target', 'helper'], `${path}.role`),
    line: { n: point(line.n, `${path}.line.n`), d: num(line.d, `${path}.line.d`) },
    segment: segment(source.segment, `${path}.segment`),
    made: made(source.made, `${path}.made`),
    how: how(source.how, `${path}.how`),
    side: oneOf(source.side, START_SIDES, `${path}.side`),
    for_lines: counts(source.for_lines, `${path}.for_lines`),
    description: optional(source, 'description', path, description),
    unfindable_marks:
      source.unfindable_marks === undefined
        ? []
        : list(source.unfindable_marks, `${path}.unfindable_marks`).map((p, i) =>
            point(p, `${path}.unfindable_marks[${i}]`)
          ),
  };
}

function mark(value: unknown, path: string): Mark {
  const source = record(value, path);
  return {
    letter: count(source.letter, `${path}.letter`),
    at: point(source.at, `${path}.at`),
    through: list(source.through, `${path}.through`).map((p, i) =>
      part(p, `${path}.through[${i}]`)
    ),
    pinched_by: optional(source, 'pinched_by', path, count),
  };
}

function creasingPlan(value: unknown, path: string): CreasingPlan {
  const source = record(value, path);
  const sheet = record(source.sheet, `${path}.sheet`);
  const steps = list(source.steps, `${path}.steps`).map((s, i) =>
    creasingStep(s, `${path}.steps[${i}]`)
  );
  steps.forEach((s, i) => {
    if (s.id !== i + 1)
      fail(`${path}.steps[${i}].id`, `must be ${i + 1}, the step's place in the plan`);
  });
  return {
    sheet: {
      width: num(sheet.width, `${path}.sheet.width`),
      height: num(sheet.height, `${path}.sheet.height`),
    },
    steps,
    marks: list(source.marks, `${path}.marks`).map((m, i) => mark(m, `${path}.marks[${i}]`)),
    free: source.free === undefined ? [] : counts(source.free, `${path}.free`),
    off_sheet: source.off_sheet === undefined ? [] : counts(source.off_sheet, `${path}.off_sheet`),
  };
}

function summary(value: unknown, path: string): Summary {
  const source = record(value, path);
  return {
    folded_creases: count(source.folded_creases, `${path}.folded_creases`),
    by_moves: count(source.by_moves, `${path}.by_moves`),
    by_bases: count(source.by_bases, `${path}.by_bases`),
    by_collapse: count(source.by_collapse, `${path}.by_collapse`),
    final_proof: oneOf(source.final_proof, ['not_run', 'passed', 'failed'], `${path}.final_proof`),
    unresolved_creases:
      source.unresolved_creases === undefined
        ? 0
        : count(source.unresolved_creases, `${path}.unresolved_creases`),
    time_ms: count(source.time_ms, `${path}.time_ms`),
    states_searched: count(source.states_searched, `${path}.states_searched`),
    stop_reason: oneOf(source.stop_reason, STOP_REASONS, `${path}.stop_reason`),
  };
}

function stop(value: unknown, path: string): Stop {
  const source = record(value, path);
  const rule = record(source.rule, `${path}.rule`);
  const families = () =>
    list(rule.families, `${path}.rule.families`).map((f, i) =>
      text(f, `${path}.rule.families[${i}]`)
    );
  switch (rule.rule) {
    case 'no_proven_move':
      return {
        at: stateRef(source.at, `${path}.at`),
        rule: { rule: 'no_proven_move', families: families() },
      };
    case 'all_visited':
      return {
        at: stateRef(source.at, `${path}.at`),
        rule: { rule: 'all_visited', families: families() },
      };
    case 'limit':
      return { at: stateRef(source.at, `${path}.at`), rule: { rule: 'limit' } };
    case 'no_collapse_past':
      return { at: stateRef(source.at, `${path}.at`), rule: { rule: 'no_collapse_past' } };
    default:
      return fail(`${path}.rule.rule`, 'is not a known stop rule');
  }
}

function refusal(value: unknown, path: string): Refusal {
  const source = record(value, path);
  return {
    stage: oneOf(source.stage, ['read', 'import', 'completion', 'search'], `${path}.stage`),
    code: text(source.code, `${path}.code`),
    message: text(source.message, `${path}.message`),
  };
}

function judgementFold(value: unknown, path: string): JudgementFold {
  const source = record(value, path);
  return { step: count(source.step, `${path}.step`), why: text(source.why, `${path}.why`) };
}

/** Read the sequencer's plan JSON, or throw a {@link PlanReadError} naming what is wrong. */
export function readPlan(json: unknown): Plan {
  const source = record(json, 'plan');
  const version = count(source.version, 'plan.version');
  if (version !== SUPPORTED_PLAN_VERSION) {
    fail('plan.version', `this build reads plan version ${SUPPORTED_PLAN_VERSION}, not ${version}`);
  }
  const steps = list(source.steps, 'plan.steps').map((s, i) => step(s, `plan.steps[${i}]`));
  const creasing = optional(source, 'creasing', 'plan', creasingPlan);
  namedCreasesAreMade(steps, creasing);
  return {
    version,
    tool_version: text(source.tool_version, 'plan.tool_version'),
    engine_version: count(source.engine_version, 'plan.engine_version'),
    input_hash: text(source.input_hash, 'plan.input_hash'),
    order: counts(source.order, 'plan.order'),
    status: oneOf(source.status, PLAN_STATUSES, 'plan.status'),
    start: oneOf<StartSide>(source.start, START_SIDES, 'plan.start'),
    steps,
    creasing,
    flat_lines: source.flat_lines === undefined ? [] : list(source.flat_lines, 'plan.flat_lines'),
    summary: summary(source.summary, 'plan.summary'),
    stop: optional(source, 'stop', 'plan', stop),
    refusal: optional(source, 'refusal', 'plan', refusal),
    judgement_folds:
      source.judgement_folds === undefined
        ? []
        : list(source.judgement_folds, 'plan.judgement_folds').map((j, i) =>
            judgementFold(j, `plan.judgement_folds[${i}]`)
          ),
    failure: optional(source, 'failure', 'plan', text),
  };
}

/**
 * Every crease a sentence names by its step (`made_by`) is one the creasing
 * plan makes, so every output can number the step that made it.
 */
function namedCreasesAreMade(steps: readonly Step[], creasing: CreasingPlan | null): void {
  const made = new Set((creasing?.steps ?? []).map((step) => step.id));
  const visit = (value: unknown, path: string): void => {
    if (Array.isArray(value)) {
      value.forEach((item, i) => visit(item, `${path}[${i}]`));
      return;
    }
    if (value === null || typeof value !== 'object') return;
    const part = value as Record<string, unknown>;
    if (part.kind === 'crease' && typeof part.made_by === 'number' && !made.has(part.made_by)) {
      fail(`${path}.made_by`, 'names a crease no creasing step makes');
    }
    for (const [key, item] of Object.entries(part)) visit(item, `${path}.${key}`);
  };
  steps.forEach((step, i) => visit(step.locating, `plan.steps[${i}].locating`));
  creasing?.steps.forEach((step, i) => {
    visit(step.how, `plan.creasing.steps[${i}].how`);
    visit(step.description, `plan.creasing.steps[${i}].description`);
  });
  creasing?.marks.forEach((mark, i) => visit(mark.through, `plan.creasing.marks[${i}].through`));
}

/**
 * The plan as the sequencer wrote it: the inverse of {@link readPlan}, which
 * reads a step's flat `kind` and its fields into one object. A stored plan is
 * written in this shape so that reading it again goes through the same checks.
 */
export function writePlan(plan: Plan): unknown {
  return {
    ...plan,
    steps: plan.steps.map(({ kind, label, locating, ...rest }) => ({
      ...rest,
      ...kind,
      ...(label === null ? {} : { label }),
      ...(locating === null ? {} : { locating }),
    })),
  };
}

/**
 * Read the Fold draft the session returns beside a plan. Each step names the
 * plan step it carries out, which must be one of `plan`'s, in increasing order.
 */
export function readFoldDraft(json: unknown, plan: Pick<Plan, 'steps'>): FoldDraft {
  const source = record(json, 'foldDraft');
  const paper = record(source.paper, 'foldDraft.paper');
  const shape = record(paper.shape, 'foldDraft.paper.shape');
  let last = -1;
  const steps = list(source.steps, 'foldDraft.steps').map((entry, i): FoldDraftStep => {
    const path = `foldDraft.steps[${i}]`;
    const item = record(entry, path);
    const planStep = count(item.planStep, `${path}.planStep`);
    if (planStep >= plan.steps.length)
      fail(`${path}.planStep`, 'names a step the plan does not have');
    if (planStep < last) fail(`${path}.planStep`, 'is out of plan order');
    last = planStep;
    const op = record(item.op, `${path}.op`);
    const choices = optional(item, 'choices', path, record);
    return {
      planStep,
      op: { ...op, kind: text(op.kind, `${path}.op.kind`) },
      ...(choices ? { choices } : {}),
    };
  });
  return {
    paper: {
      shape: { ...shape, kind: text(shape.kind, 'foldDraft.paper.shape.kind') },
      startSide: oneOf(paper.startSide, START_SIDES, 'foldDraft.paper.startSide'),
    },
    steps,
  };
}

/** The label `step` should carry, read once so no caller derives it twice. */
export function stepLabel(step: Pick<Step, 'locating'>): string | null {
  return locatingLabel(step.locating);
}

export { howLabel };
