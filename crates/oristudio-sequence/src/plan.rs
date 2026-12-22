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

use crate::digest::StateRef;
use crate::forms::Refusal;

/// Bumped when a plan written by an older build would read differently.
pub const PLAN_VERSION: u32 = 1;

pub const TOOL_VERSION: &str = env!("CARGO_PKG_VERSION");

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
    pub steps: Vec<Step>,
    pub summary: Summary,
    /// Why the plan is `failed`, when the engine refused the pattern.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refusal: Option<Refusal>,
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
    /// guidance, never a named move.
    GuidedCollapse,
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
            StepKind::GuidedCollapse => Proof::Guidance,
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
/// The fields are private so that every `Step` has a proof its kind allows;
/// use the constructors, or deserialize.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "StepWire", into = "StepWire")]
pub struct Step {
    kind: StepKind,
    operation: String,
    before: StateRef,
    after: StateRef,
    creases: Vec<CreaseRef>,
    references: Vec<Reference>,
}

impl Step {
    /// `operation` is the engine entry point that replays the step, e.g.
    /// `State::fold`.
    pub fn new(
        kind: StepKind,
        operation: impl Into<String>,
        before: StateRef,
        after: StateRef,
        creases: Vec<CreaseRef>,
        references: Vec<Reference>,
    ) -> Step {
        Step {
            kind,
            operation: operation.into(),
            before,
            after,
            creases,
            references,
        }
    }

    pub fn kind(&self) -> &StepKind {
        &self.kind
    }

    pub fn proof(&self) -> Proof {
        self.kind.proof()
    }

    pub fn operation(&self) -> &str {
        &self.operation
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
}

#[derive(Serialize, Deserialize)]
struct StepWire {
    #[serde(flatten)]
    kind: StepKind,
    proof: Proof,
    operation: String,
    before: StateRef,
    after: StateRef,
    creases: Vec<CreaseRef>,
    references: Vec<Reference>,
}

impl From<Step> for StepWire {
    fn from(step: Step) -> StepWire {
        StepWire {
            proof: step.kind.proof(),
            kind: step.kind,
            operation: step.operation,
            before: step.before,
            after: step.after,
            creases: step.creases,
            references: step.references,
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
        Ok(Step {
            kind: wire.kind,
            operation: wire.operation,
            before: wire.before,
            after: wire.after,
            creases: wire.creases,
            references: wire.references,
        })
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
    /// The sequencer has no search yet.
    NotImplemented,
    /// The backwards search reached a flat sheet or a known base.
    Complete,
    /// Nothing left to propose before the state limit.
    Exhausted,
    StateLimit,
    TimeLimit,
    /// The engine refused the pattern: see `Plan::refusal`.
    NoFinishedForm,
    FinalProofFailed,
}

impl StopReason {
    pub fn as_str(self) -> &'static str {
        match self {
            StopReason::NotImplemented => "not_implemented",
            StopReason::Complete => "complete",
            StopReason::Exhausted => "exhausted",
            StopReason::StateLimit => "state_limit",
            StopReason::TimeLimit => "time_limit",
            StopReason::NoFinishedForm => "no_finished_form",
            StopReason::FinalProofFailed => "final_proof_failed",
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
            steps: Vec::new(),
            summary: Summary {
                folded_creases: 0,
                by_moves: 0,
                by_bases: 0,
                by_collapse: 0,
                final_proof: FinalProof::NotRun,
                time_ms,
                states_searched: 0,
                stop_reason: StopReason::NoFinishedForm,
            },
            refusal: Some(refusal),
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
