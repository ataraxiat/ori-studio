/**
 * The sequencer's plan, as TypeScript reads it. Mirrors the serde JSON of
 * `crates/oristudio-sequence/src/plan.rs`, `plan_op/mod.rs` and
 * `creasing/model.rs`: snake_case keys, enums tagged as serde writes them.
 * Nothing is computed here, and nothing is generated: `readPlan` is the only
 * way a value of these types is made, so a `Plan` has already been through the
 * checks `Step::new` makes in Rust.
 *
 * A `PlanOp` is kept as the JSON it arrived as. The app never reads a fold's
 * line, seed or placement: those belong to the Fold engine, and the words for
 * a fold's direction come from the Fold workspace's replay of the draft.
 */

export type Point = readonly [number, number];
export type Segment = readonly [Point, Point];

export type StartSide = 'front' | 'back';

export type PlanStatus = 'move_by_move' | 'collapse_then_moves' | 'collapse_only' | 'failed';

export type Proof = 'replayed' | 'guidance' | 'judgement';

export type KnownBase = 'kite' | 'blintz' | 'preliminary' | 'waterbomb' | 'fish' | 'bird' | 'frog';

export type MoveFamily =
  | 'valley'
  | 'mountain'
  | 'inside_reverse'
  | 'outside_reverse'
  | 'petal'
  | 'squash'
  | 'rabbit_ear'
  | 'swivel'
  | 'crimp'
  | 'tuck'
  | 'open_sink'
  | 'closed_sink';

/** A crease as the sequencer writes a `SheetSegment`: its two ends. */
export interface SheetSegment {
  readonly a: Point;
  readonly b: Point;
}

/** One area of the collapse's working order: a vertex and the creases first reached there. */
export interface WorkingArea {
  readonly vertex: Point;
  /** The area that is this one's mirror image, by place in `areas`; the two sit side by side. */
  readonly mirror: number | null;
  readonly reach: number | null;
  readonly creases: readonly SheetSegment[];
}

/** The guided collapse's suggested working order, a heuristic whose note says so. */
export interface WorkingOrder {
  readonly note: string;
  readonly areas: readonly WorkingArea[];
}

export type StepKind =
  | { readonly kind: 'precrease'; readonly exact: boolean }
  | { readonly kind: 'base'; readonly base: KnownBase }
  /** `order` is null in a plan an older build wrote. */
  | { readonly kind: 'guided_collapse'; readonly order: WorkingOrder | null }
  | { readonly kind: 'move'; readonly family: MoveFamily }
  | { readonly kind: 'turn_over' }
  | { readonly kind: 'repeat'; readonly of: number; readonly copies: number };

export type PlanOpTag =
  | 'fold'
  | 'precrease'
  | 'turn_over'
  | 'rotate'
  | 'reverse'
  | 'crimp'
  | 'tuck'
  | 'sink'
  | 'squash'
  | 'petal'
  | 'rabbit_ear'
  | 'collapse';

/** One operation, as the JSON the sequencer wrote. Only its tag is read here. */
export type PlanOp = { readonly op: PlanOpTag } & Readonly<Record<string, unknown>>;

export interface StateRef {
  readonly digest: string;
  readonly mountains: number;
  readonly valleys: number;
  readonly faces: number;
}

export type CreaseChange = 'made' | 'reversed' | 'opened' | 'restored';

export interface CreaseRef {
  readonly from: Point;
  readonly to: Point;
  readonly change: CreaseChange;
}

export type ReferenceKind = 'edge' | 'corner' | 'crease' | 'point' | 'flap';

/** A named thing an instruction points at. Never a measurement. */
export interface Reference {
  readonly kind: ReferenceKind;
  readonly name: string;
}

export type EdgeSide = 'left' | 'right' | 'bottom' | 'top';
export type CornerName = 'sw' | 'se' | 'nw' | 'ne';

export type Part =
  | { readonly kind: 'edge'; readonly side: EdgeSide | null; readonly segment: Segment }
  | { readonly kind: 'corner'; readonly corner: CornerName | null; readonly at: Point }
  | { readonly kind: 'crease'; readonly made_by: number | null; readonly segment: Segment }
  | { readonly kind: 'point'; readonly letter: number; readonly at: Point }
  | { readonly kind: 'flap'; readonly at: Point };

export interface Construction {
  readonly axiom: number;
  readonly inputs: readonly Part[];
  readonly root: number;
}

export type How =
  | { readonly kind: 'exact'; readonly construction: Construction }
  | { readonly kind: 'press'; readonly along: Part }
  | {
      readonly kind: 'approximate';
      readonly construction: Construction;
      readonly error_percent: number;
    }
  | { readonly kind: 'by_eye' };

export type Locating =
  | { readonly by: 'existing'; readonly part: Part }
  | { readonly by: 'construction'; readonly how: How; readonly step: number | null };

export interface Step {
  readonly kind: StepKind;
  readonly proof: Proof;
  readonly op: PlanOp;
  readonly before: StateRef;
  readonly after: StateRef;
  readonly creases: readonly CreaseRef[];
  readonly references: readonly Reference[];
  readonly locating: Locating | null;
  /** What `locating` earns, as the sequencer wrote it; `readPlan` has checked it. */
  readonly label: string | null;
}

export type Description = {
  readonly kind: 'fraction';
  readonly numerator: number;
  readonly denominator: number;
  readonly edge: Part;
  readonly from: Part;
};

export type CreasingRole = 'target' | 'helper';
export type PaperSide = 'front' | 'back';

export type Made =
  { readonly kind: 'whole' } | { readonly kind: 'pinches'; readonly spans: readonly Segment[] };

export interface CreasingStep {
  readonly id: number;
  readonly role: CreasingRole;
  readonly line: { readonly n: Point; readonly d: number };
  readonly segment: Segment;
  readonly made: Made;
  readonly how: How;
  readonly side: PaperSide;
  readonly for_lines: readonly number[];
  readonly description: Description | null;
  readonly unfindable_marks: readonly Point[];
}

export interface Mark {
  readonly letter: number;
  readonly at: Point;
  readonly through: readonly Part[];
  readonly pinched_by: number | null;
}

export interface CreasingPlan {
  readonly sheet: { readonly width: number; readonly height: number };
  readonly steps: readonly CreasingStep[];
  readonly marks: readonly Mark[];
  readonly free: readonly number[];
  readonly off_sheet: readonly number[];
}

export type FinalProof = 'not_run' | 'passed' | 'failed';

export type StopReason =
  | 'complete'
  | 'exhausted'
  | 'state_limit'
  | 'time_limit'
  | 'no_finished_form'
  | 'final_proof_failed'
  | 'stopped';

export interface Summary {
  readonly folded_creases: number;
  readonly by_moves: number;
  readonly by_bases: number;
  readonly by_collapse: number;
  readonly final_proof: FinalProof;
  readonly unresolved_creases: number;
  readonly time_ms: number;
  readonly states_searched: number;
  readonly stop_reason: StopReason;
}

export type StopRule =
  | { readonly rule: 'no_proven_move'; readonly families: readonly string[] }
  | { readonly rule: 'all_visited'; readonly families: readonly string[] }
  | { readonly rule: 'limit' }
  | { readonly rule: 'no_collapse_past' };

export interface Stop {
  readonly at: StateRef;
  readonly rule: StopRule;
}

export interface Refusal {
  readonly stage: 'read' | 'import' | 'completion' | 'search';
  readonly code: string;
  readonly message: string;
}

export interface JudgementFold {
  readonly step: number;
  readonly why: string;
}

export interface Plan {
  readonly version: number;
  readonly tool_version: string;
  readonly engine_version: number;
  readonly input_hash: string;
  readonly order: readonly number[];
  readonly status: PlanStatus;
  readonly start: StartSide;
  readonly steps: readonly Step[];
  readonly creasing: CreasingPlan | null;
  readonly flat_lines: readonly unknown[];
  readonly summary: Summary;
  readonly stop: Stop | null;
  readonly refusal: Refusal | null;
  readonly judgement_folds: readonly JudgementFold[];
  readonly failure: string | null;
}

/** The Fold wire op of one draft step, exactly as the bridge serializes it. */
export type FoldWireOp = Readonly<Record<string, unknown>> & { readonly kind: string };

export interface FoldDraftStep {
  /** The index in `Plan.steps` this Fold step carries out. */
  readonly planStep: number;
  readonly op: FoldWireOp;
  /** A compound fold's choices, as the bridge serializes them; replayed without them it can land elsewhere. */
  readonly choices?: Readonly<Record<string, unknown>>;
}

/** The paper the draft was replayed on: the sheet the pattern's import adopted, in the sequence file's spelling. */
export interface FoldDraftPaper {
  readonly shape: Readonly<Record<string, unknown>> & { readonly kind: string };
  readonly startSide: StartSide;
}

export interface FoldDraft {
  readonly paper: FoldDraftPaper;
  readonly steps: readonly FoldDraftStep[];
}
