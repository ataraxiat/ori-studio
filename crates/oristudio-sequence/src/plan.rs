//! The plan document (spec 6.7): what the sequencer returns and what the app
//! shows. It is versioned JSON.
//!
//! A plan claims only what the engine proved. A step's `proof` says how much:
//! `replayed` means the engine's own operation took the state before to the
//! state after; `guidance` means only the endpoints are known (a guided
//! collapse); `judgement` means a fold made by eye. The step kinds fix which
//! proofs can occur, and [`Step`] refuses to deserialize an impossible pair,
//! so a stored plan cannot say a collapse was replayed or a move was a guess.

use serde::{Deserialize, Serialize};

use oristudio_fold::StartSide;
use oristudio_fold::anchor::SheetSegment;

use crate::creasing::{CreasingPlan, How, Part, StepId};
use crate::digest::StateRef;
use crate::forms::Refusal;
use crate::guided::WorkingOrder;
use crate::plan_op::PlanOp;

/// Bumped when a plan written by an older build would read differently.
pub const PLAN_VERSION: u32 = 1;

pub const TOOL_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Whether this build searches for named moves (the `move-search` feature).
pub const MOVE_SEARCH: bool = cfg!(feature = "move-search");

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    pub version: u32,
    pub tool_version: String,
    pub engine_version: u32,
    /// Hash of the crease pattern the plan is for.
    pub input_hash: String,
    /// The chosen layer order, as its choice vector.
    pub order: Vec<usize>,
    pub status: PlanStatus,
    /// The side of the blank sheet that faces up at the start.
    pub start: StartSide,
    pub steps: Vec<Step>,
    /// The precreases' construction plan, which their steps' locatings and
    /// lettered points refer to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub creasing: Option<CreasingPlan>,
    /// The pattern's own flat lines (FOLD `F`), which the final proof allows
    /// beside the finished form's creases, as it allows the precreases'.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flat_lines: Vec<SheetSegment>,
    pub summary: Summary,
    /// Where the backwards search stopped short of a flat sheet or a known
    /// base, and what stopped it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop: Option<Stop>,
    /// Why the plan is `failed`, when the engine refused the pattern.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refusal: Option<Refusal>,
    /// Moves still found by judgement after the crease-locating rounds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub judgement_folds: Vec<JudgementFold>,
    /// Why the plan is `failed`, when its final proof failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<String>,
}

/// A move whose fold line is still found by judgement after the
/// crease-locating rounds (spec 6.5), by its step, and why no exact
/// construction was found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JudgementFold {
    pub step: usize,
    pub why: String,
}

/// The state the backwards search stopped at, short of a flat sheet or a
/// known base, and the rule that stopped it (spec 8.3 rule 2: the report
/// names a family or rule and the state where it fails).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stop {
    pub at: StateRef,
    pub rule: StopRule,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "rule", rename_all = "snake_case")]
pub enum StopRule {
    /// No enabled family proposes a proven last move here.
    NoProvenMove { families: Vec<String> },
    /// Every proven last move here leads to a state already searched.
    AllVisited { families: Vec<String> },
    /// A state or time limit ended the search before this state was
    /// searched.
    Limit,
    /// The search went past this state, but no state past it has a guided
    /// collapse.
    NoCollapsePast,
}

impl StopRule {
    pub fn describe(&self) -> String {
        match self {
            StopRule::NoProvenMove { families } => format!(
                "no proven last move from the enabled families ({})",
                families.join(", ")
            ),
            StopRule::AllVisited { families } => format!(
                "every proven last move from the enabled families ({}) leads to a state already searched",
                families.join(", ")
            ),
            StopRule::Limit => "the search limit was reached before this state was searched".into(),
            StopRule::NoCollapsePast => {
                "the search went past this state, but no state past it has a guided collapse".into()
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanStatus {
    /// Every fold is a proven named move or a known base.
    MoveByMove,
    /// A guided collapse, then at least one proven move.
    CollapseThenMoves,
    /// A guided collapse reaches the finished form.
    CollapseOnly,
    /// No valid finished form, or the final proof failed.
    Failed,
}

impl PlanStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            PlanStatus::MoveByMove => "move_by_move",
            PlanStatus::CollapseThenMoves => "collapse_then_moves",
            PlanStatus::CollapseOnly => "collapse_only",
            PlanStatus::Failed => "failed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Proof {
    Replayed,
    Guidance,
    Judgement,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StepKind {
    /// Creases made on the flat sheet. Not `exact` when a crease has no exact
    /// construction and is a fold by eye.
    Precrease {
        exact: bool,
    },
    /// A known base, replayed from its stored sequence.
    Base {
        base: KnownBase,
    },
    /// The one simultaneous collapse from the creased sheet to a state:
    /// guidance, never a named move. Its working order is a heuristic, and
    /// absent from a plan an older build wrote.
    GuidedCollapse {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        order: Option<WorkingOrder>,
    },
    Move {
        family: MoveFamily,
    },
    TurnOver,
    /// The previous step again on mirror-image or rotated flaps; each copy is
    /// proven separately.
    Repeat {
        of: u32,
        copies: u32,
    },
}

impl StepKind {
    /// The only proof this kind of step can carry.
    pub fn proof(&self) -> Proof {
        match self {
            StepKind::Precrease { exact: false } => Proof::Judgement,
            StepKind::GuidedCollapse { .. } => Proof::Guidance,
            StepKind::Precrease { .. }
            | StepKind::Base { .. }
            | StepKind::Move { .. }
            | StepKind::TurnOver
            | StepKind::Repeat { .. } => Proof::Replayed,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KnownBase {
    Kite,
    Blintz,
    Preliminary,
    Waterbomb,
    Fish,
    Bird,
    Frog,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MoveFamily {
    Valley,
    Mountain,
    InsideReverse,
    OutsideReverse,
    Petal,
    Squash,
    RabbitEar,
    Swivel,
    Crimp,
    Tuck,
    OpenSink,
    ClosedSink,
}

impl MoveFamily {
    pub fn is_reverse(self) -> bool {
        matches!(self, MoveFamily::InsideReverse | MoveFamily::OutsideReverse)
    }
}

/// One step of a plan.
///
/// The fields are private so that every `Step` has a proof its kind allows,
/// an operation its kind can be (a collapse is never a move, a move is the
/// family it says), and the label its locating earns; use [`Step::new`], or
/// deserialize, which checks the same.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "StepWire", into = "StepWire")]
pub struct Step {
    kind: StepKind,
    op: PlanOp,
    before: StateRef,
    after: StateRef,
    creases: Vec<CreaseRef>,
    references: Vec<Reference>,
    locating: Option<Locating>,
}

/// How the folder finds the line a step folds along (spec 6.5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "by", rename_all = "snake_case")]
pub enum Locating {
    /// The line is already on the model: a crease, a folded edge or the
    /// paper's edge.
    Existing { part: Part },
    /// A construction, exact or labelled. For a precrease, `step` is its
    /// step in the plan's creasing plan, which its parts' crease numbers
    /// refer to.
    Construction {
        how: How,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        step: Option<StepId>,
    },
}

impl Locating {
    pub fn is_exact(&self) -> bool {
        match self {
            Locating::Existing { .. } => true,
            Locating::Construction { how, .. } => how.is_exact(),
        }
    }

    /// "Approximate: ..." or "By eye"; none when the line is found exactly.
    pub fn label(&self) -> Option<String> {
        match self {
            Locating::Existing { .. } => None,
            Locating::Construction { how, .. } => how.accuracy().label(),
        }
    }

    /// Every sentence the locating shows, for the wording check.
    pub fn sentences(&self) -> Vec<String> {
        let mut out = Vec::new();
        match self {
            Locating::Existing { part } => out.push(part.name()),
            Locating::Construction { how, .. } => out.extend(how.sentence()),
        }
        out
    }
}

impl Step {
    /// A step, refused when its operation is not one its kind can be, or a
    /// precrease's exactness is not what its locating shows.
    pub fn new(
        kind: StepKind,
        op: PlanOp,
        before: StateRef,
        after: StateRef,
        creases: Vec<CreaseRef>,
        references: Vec<Reference>,
        locating: Option<Locating>,
    ) -> Result<Step, String> {
        check_kind(&kind, &op, locating.as_ref())?;
        Ok(Step {
            kind,
            op,
            before,
            after,
            creases,
            references,
            locating,
        })
    }

    pub fn kind(&self) -> &StepKind {
        &self.kind
    }

    pub fn proof(&self) -> Proof {
        self.kind.proof()
    }

    /// The operation that replays the step on any state of its form.
    pub fn op(&self) -> &PlanOp {
        &self.op
    }

    pub fn before(&self) -> &StateRef {
        &self.before
    }

    pub fn after(&self) -> &StateRef {
        &self.after
    }

    pub fn creases(&self) -> &[CreaseRef] {
        &self.creases
    }

    pub fn references(&self) -> &[Reference] {
        &self.references
    }

    pub fn locating(&self) -> Option<&Locating> {
        self.locating.as_ref()
    }

    pub fn label(&self) -> Option<String> {
        self.locating.as_ref().and_then(Locating::label)
    }

    /// The instruction text the step shows besides its label: its
    /// locating's sentences and its references' names.
    pub fn sentences(&self) -> Vec<String> {
        let mut out: Vec<String> = self.locating.iter().flat_map(Locating::sentences).collect();
        out.extend(self.references.iter().map(|r| r.name.clone()));
        out
    }
}

/// Which operations a kind of step can carry.
fn check_kind(kind: &StepKind, op: &PlanOp, locating: Option<&Locating>) -> Result<(), String> {
    let fits = match kind {
        StepKind::Precrease { exact } => {
            matches!(op, PlanOp::Precrease { .. })
                && locating.is_some_and(|l| l.is_exact() == *exact)
        }
        StepKind::GuidedCollapse { order } => {
            if let Some(order) = order {
                order.check()?;
            }
            matches!(op, PlanOp::Collapse { .. })
        }
        StepKind::TurnOver => matches!(op, PlanOp::TurnOver),
        StepKind::Move { family } => op.family() == Some(*family),
        StepKind::Repeat { .. } => op.family().is_some(),
        StepKind::Base { .. } => true,
    };
    if fits {
        Ok(())
    } else {
        Err(format!(
            "a {kind:?} step cannot carry this operation or locating: {op:?}, {locating:?}"
        ))
    }
}

#[derive(Serialize, Deserialize)]
struct StepWire {
    #[serde(flatten)]
    kind: StepKind,
    proof: Proof,
    op: PlanOp,
    before: StateRef,
    after: StateRef,
    creases: Vec<CreaseRef>,
    references: Vec<Reference>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    locating: Option<Locating>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    label: Option<String>,
}

impl From<Step> for StepWire {
    fn from(step: Step) -> StepWire {
        StepWire {
            proof: step.kind.proof(),
            label: step.label(),
            kind: step.kind,
            op: step.op,
            before: step.before,
            after: step.after,
            creases: step.creases,
            references: step.references,
            locating: step.locating,
        }
    }
}

impl TryFrom<StepWire> for Step {
    type Error = String;

    fn try_from(wire: StepWire) -> Result<Step, String> {
        let allowed = wire.kind.proof();
        if wire.proof != allowed {
            return Err(format!(
                "a {:?} step carries the proof {allowed:?}, not {:?}",
                wire.kind, wire.proof
            ));
        }
        let label = wire.locating.as_ref().and_then(Locating::label);
        if wire.label != label {
            return Err(format!(
                "the step is labelled {:?}, but its locating earns {label:?}",
                wire.label
            ));
        }
        Step::new(
            wire.kind,
            wire.op,
            wire.before,
            wire.after,
            wire.creases,
            wire.references,
            wire.locating,
        )
    }
}

/// A crease a step touches, by its end points on the sheet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreaseRef {
    pub from: [f64; 2],
    pub to: [f64; 2],
    pub change: CreaseChange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CreaseChange {
    Made,
    Reversed,
    Opened,
    Restored,
}

/// A named thing an instruction points at: "the bottom edge", "the centre
/// crease". Never a measurement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reference {
    pub kind: ReferenceKind,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceKind {
    Edge,
    Corner,
    Crease,
    Point,
    Flap,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    /// Mountains and valleys of the finished form.
    pub folded_creases: usize,
    pub by_moves: usize,
    pub by_bases: usize,
    pub by_collapse: usize,
    pub final_proof: FinalProof,
    /// Fold lines with neither a folding construction nor an honest label
    /// after the crease-locating rounds (spec 6.5).
    #[serde(default)]
    pub unresolved_creases: usize,
    pub time_ms: u64,
    pub states_searched: u64,
    pub stop_reason: StopReason,
}

impl Summary {
    pub fn explained(&self) -> usize {
        self.by_moves + self.by_bases + self.by_collapse
    }

    pub fn unexplained(&self) -> usize {
        self.folded_creases.saturating_sub(self.explained())
    }
}

/// The replay from a blank sheet (spec 6.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FinalProof {
    NotRun,
    Passed,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    /// The backwards search reached a flat sheet or a known base.
    Complete,
    /// Nothing left to propose before the state limit.
    Exhausted,
    StateLimit,
    TimeLimit,
    /// The engine refused the pattern: see `Plan::refusal`.
    NoFinishedForm,
    FinalProofFailed,
    /// The owner stopped the search.
    Stopped,
}

impl StopReason {
    pub fn as_str(self) -> &'static str {
        match self {
            StopReason::Complete => "complete",
            StopReason::Exhausted => "exhausted",
            StopReason::StateLimit => "state_limit",
            StopReason::TimeLimit => "time_limit",
            StopReason::NoFinishedForm => "no_finished_form",
            StopReason::FinalProofFailed => "final_proof_failed",
            StopReason::Stopped => "stopped",
        }
    }
}

impl Plan {
    /// The plan for a pattern the engine refused: no steps, no order.
    pub fn refused(input_hash: String, refusal: Refusal, time_ms: u64) -> Plan {
        Plan {
            version: PLAN_VERSION,
            tool_version: TOOL_VERSION.to_string(),
            engine_version: oristudio_fold::FOLD_ENGINE_VERSION,
            input_hash,
            order: Vec::new(),
            status: PlanStatus::Failed,
            start: StartSide::Front,
            steps: Vec::new(),
            creasing: None,
            flat_lines: Vec::new(),
            summary: Summary {
                folded_creases: 0,
                by_moves: 0,
                by_bases: 0,
                by_collapse: 0,
                final_proof: FinalProof::NotRun,
                unresolved_creases: 0,
                time_ms,
                states_searched: 0,
                stop_reason: StopReason::NoFinishedForm,
            },
            stop: None,
            refusal: Some(refusal),
            judgement_folds: Vec::new(),
            failure: None,
        }
    }

    /// Named moves in the plan, as the gates count them.
    pub fn moves(&self) -> impl Iterator<Item = MoveFamily> + '_ {
        self.steps.iter().filter_map(|step| match step.kind() {
            StepKind::Move { family } => Some(*family),
            _ => None,
        })
    }

    pub fn bases(&self) -> impl Iterator<Item = KnownBase> + '_ {
        self.steps.iter().filter_map(|step| match step.kind() {
            StepKind::Base { base } => Some(*base),
            _ => None,
        })
    }
}
