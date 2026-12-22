//! Plan operations that replay on any state of the same form (spec 6.6).
//!
//! The engine's requests name lines, sides and some points in the parent's
//! model frame, which the root face fixes, and a few choices by "above" in
//! that frame. A plan is proven by a replay from a blank sheet whose states
//! have the searched states' form but not their roots, face numbers or
//! frames. So a [`PlanOp`] names everything by the sheet:
//!
//! - a line by two sheet points whose images lie on it ([`Through`]), a side
//!   by a sheet point on it, a model point by a sheet point, and a model
//!   direction by a sheet vector on a named face ([`Heading`]), which that
//!   face's isometry carries into any frame;
//! - an order the engine stored by witnesses ([`WitnessOrder`]): FOLD
//!   `faceOrders`, which no frame changes;
//! - "above" (an opening's blocks, a pocket, a tuck's placement) as the
//!   viewer sees it, as the direction and a seed's layer count already are.
//!
//! The viewer's words mean the same paper motion in two frames only when the
//! viewer sees the same side of the paper, so each such step records which
//! side that was ([`Facing`]). A replay that sees the other side is refused,
//! not folded the other way: its picture would show the other side.

use oristudio_fold::{
    ClosurePolicy, CollapseNamed, CrimpFold, Direction, Extent, Isometry, PetalFold, Placement,
    PlainFold, RabbitEar, ReverseChoices, ReverseFold, ReverseKind, Seed, Sheet, SinkChoices,
    SinkFold, SinkKind, Squash, StartSide, State, TuckChoices, TuckFold, VertexChoices,
    WitnessOrder,
};
use serde::{Deserialize, Serialize};

use crate::plan::MoveFamily;
use crate::prove::Forward;
use crate::symmetry::Variant;

mod name;
mod resolve;
mod transform;

type Point = [f64; 2];

/// A line, by two sheet points whose images lie on it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Through {
    pub a: Point,
    pub b: Point,
}

/// A model-frame direction: `along`, a vector in the sheet frame of the face
/// at `on`, carried by that face's isometry.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Heading {
    pub on: Point,
    pub along: [f64; 2],
}

/// Whether the viewer the step was written for sees the paper's front at the
/// sheet point `at`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Facing {
    pub at: Point,
    pub front: bool,
}

/// One flap's opening: each block's faces by sheet points, the block the
/// viewer sees above first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SeenOpening {
    pub above: Vec<Point>,
    pub below: Vec<Point>,
}

/// A closed sink's pocket: a sheet point on the face the viewer sees just
/// above it, and on the face just below.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SeenPocket {
    pub above: Point,
    pub below: Point,
}

/// A petal fold's line H: an existing crease's, or through its two ends.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "by")]
pub enum PetalLine {
    Crease { line: Through },
    Ends { from: Point, to: Point },
}

/// One operation of a plan, named by the sheet (see the module docs).
/// Directions, seeds' layer counts and placements are as the viewer of
/// `facing` sees them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "op")]
pub enum PlanOp {
    Fold {
        line: Through,
        /// A sheet point on the side that moves.
        toward: Point,
        direction: Direction,
        seed: Seed,
        #[serde(default)]
        placement: Placement,
        #[serde(default)]
        closure: ClosurePolicy,
        facing: Facing,
    },
    /// Fold and unfold; partial when `extent` is not the whole line.
    Precrease {
        line: Through,
        toward: Point,
        direction: Direction,
        seed: Seed,
        #[serde(default)]
        extent: Extent,
        facing: Facing,
    },
    TurnOver,
    /// The view, counter-clockwise, in radians.
    Rotate {
        angle: f64,
    },
    Reverse {
        line: Through,
        /// A sheet point on the tip's side.
        tip: Point,
        anchor: Seed,
        kind: ReverseKind,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        openings: Vec<SeenOpening>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        order: Option<WitnessOrder>,
        facing: Facing,
    },
    Crimp {
        first: Through,
        second: Through,
        /// A sheet point on the side of `first` that the tip is on.
        tip: Point,
        anchor: Seed,
        kind: ReverseKind,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        openings: Vec<SeenOpening>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        order: Option<WitnessOrder>,
        facing: Facing,
    },
    Tuck {
        line: Through,
        toward: Point,
        direction: Direction,
        seed: Seed,
        target: Point,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        additional_targets: Vec<Point>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        order: Option<WitnessOrder>,
        facing: Facing,
    },
    Sink {
        line: Through,
        tip: Point,
        anchor: Seed,
        kind: SinkKind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pocket: Option<SeenPocket>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        order: Option<WitnessOrder>,
        facing: Facing,
    },
    Squash {
        flap: Point,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<Heading>,
        direction: Direction,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        hinge: Option<Through>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        opening: Option<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        order: Option<WitnessOrder>,
        facing: Facing,
    },
    Petal {
        hinge: PetalLine,
        petal: Point,
        direction: Direction,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        order: Option<WitnessOrder>,
        facing: Facing,
    },
    RabbitEar {
        corners: [Point; 3],
        emergent: Heading,
        layers: Seed,
        stayer: Point,
        direction: Direction,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        order: Option<WitnessOrder>,
        facing: Facing,
    },
    /// The one simultaneous collapse: the creases named by sheet stretches,
    /// the order by witnesses. Guidance, never a named move.
    Collapse {
        named: CollapseNamed,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        held_at: Option<Point>,
        order: WitnessOrder,
    },
}

/// An operation as the engine takes it, in one state's model frame, with the
/// choices that decide its landing.
#[derive(Debug, Clone, PartialEq)]
pub enum EngineOp {
    Fold(PlainFold),
    Precrease(PlainFold, Extent),
    TurnOver,
    Rotate(f64),
    Reverse(ReverseFold, ReverseChoices),
    Crimp(CrimpFold, ReverseChoices),
    Tuck(TuckFold, TuckChoices),
    Sink(SinkFold, SinkChoices),
    Squash(Squash, VertexChoices),
    Petal(PetalFold, VertexChoices),
    RabbitEar(RabbitEar, VertexChoices),
    Collapse {
        named: CollapseNamed,
        held_at: Option<Point>,
        order: WitnessOrder,
    },
}

impl From<Forward> for EngineOp {
    fn from(forward: Forward) -> EngineOp {
        match forward {
            Forward::Plain(op) => EngineOp::Fold(op),
            Forward::Reverse(op, c) => EngineOp::Reverse(op, c),
            Forward::Crimp(op, c) => EngineOp::Crimp(op, c),
            Forward::Tuck(op, c) => EngineOp::Tuck(op, c),
            Forward::Sink(op, c) => EngineOp::Sink(op, c),
            Forward::Squash(op, c) => EngineOp::Squash(op, c),
        }
    }
}

/// Why an operation does not apply to a state.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum OpRefusal {
    /// A sheet point names nothing here (off the paper, on the line it
    /// should name a side of), or a model value has no sheet name.
    #[error("the {0} names nothing on this paper")]
    Unnamed(&'static str),
    /// The viewer sees the other side of the paper than the step was
    /// written for: a turn-over is missing.
    #[error("the viewer sees the other side of the paper than the step was written for")]
    TurnedOver,
    #[error("the engine refuses the move ({0})")]
    Refused(&'static str),
    /// It lands more than one way and no stored choice picks one.
    #[error("the move lands more than one way and nothing stored picks one")]
    Undecided,
    /// A stored choice no longer resolves.
    #[error("a stored choice no longer resolves")]
    Broken,
    #[error("the collapse folds short of flat")]
    Spatial,
}

impl Facing {
    /// The viewer of `state`, at its root face.
    pub fn of(state: &State) -> Option<Facing> {
        let root = state.root();
        Some(Facing {
            at: state.face_witness(root)?,
            front: state.front_up(root)? != state.view().flipped,
        })
    }

    /// Whether the viewer of `state` sees the side this facing names:
    /// [`OpRefusal::TurnedOver`] when a turn-over is missing.
    pub fn check(&self, state: &State) -> Result<(), OpRefusal> {
        let face = *state
            .faces_holding(self.at)
            .first()
            .ok_or(OpRefusal::Unnamed("facing point"))?;
        let front = state
            .front_up(face)
            .ok_or(OpRefusal::Unnamed("facing point"))?
            != state.view().flipped;
        if front == self.front {
            Ok(())
        } else {
            Err(OpRefusal::TurnedOver)
        }
    }
}

impl PlanOp {
    /// Resolve and apply: the state the engine lands.
    pub fn apply(&self, state: &State) -> Result<State, OpRefusal> {
        self.resolve(state)?.apply(state)
    }

    pub fn facing(&self) -> Option<&Facing> {
        match self {
            PlanOp::TurnOver | PlanOp::Rotate { .. } | PlanOp::Collapse { .. } => None,
            PlanOp::Fold { facing, .. }
            | PlanOp::Precrease { facing, .. }
            | PlanOp::Reverse { facing, .. }
            | PlanOp::Crimp { facing, .. }
            | PlanOp::Tuck { facing, .. }
            | PlanOp::Sink { facing, .. }
            | PlanOp::Squash { facing, .. }
            | PlanOp::Petal { facing, .. }
            | PlanOp::RabbitEar { facing, .. } => Some(facing),
        }
    }

    /// The named move this is; none for a precrease, a change of view or a
    /// collapse, which no plan may count as a named move.
    pub fn family(&self) -> Option<MoveFamily> {
        Some(match self {
            PlanOp::Precrease { .. }
            | PlanOp::TurnOver
            | PlanOp::Rotate { .. }
            | PlanOp::Collapse { .. } => return None,
            PlanOp::Fold { direction, .. } => match direction {
                Direction::Valley => MoveFamily::Valley,
                Direction::Mountain => MoveFamily::Mountain,
            },
            PlanOp::Reverse { kind, .. } => match kind {
                ReverseKind::Inside => MoveFamily::InsideReverse,
                ReverseKind::Outside => MoveFamily::OutsideReverse,
            },
            PlanOp::Crimp { .. } => MoveFamily::Crimp,
            PlanOp::Tuck { .. } => MoveFamily::Tuck,
            PlanOp::Sink { kind, .. } => match kind {
                SinkKind::Open => MoveFamily::OpenSink,
                SinkKind::Closed => MoveFamily::ClosedSink,
            },
            PlanOp::Squash { .. } => MoveFamily::Squash,
            PlanOp::Petal { .. } => MoveFamily::Petal,
            PlanOp::RabbitEar { .. } => MoveFamily::RabbitEar,
        })
    }
}

/// The engine's placement is in the model frame; a plan's is the viewer's.
/// The map is its own inverse.
fn seen_placement(placement: &Placement, flipped: bool) -> Placement {
    match (placement, flipped) {
        (Placement::Over { at }, true) => Placement::Under { at: *at },
        (Placement::Under { at }, true) => Placement::Over { at: *at },
        (other, _) => other.clone(),
    }
}

fn linear(t: &Isometry, v: [f64; 2]) -> [f64; 2] {
    let [a, b, _, d, e, _] = t.0;
    [a * v[0] + b * v[1], d * v[0] + e * v[1]]
}

/// A plan's operations from a blank sheet: what a known base stores.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlanSequence {
    pub start: StartSide,
    pub ops: Vec<PlanOp>,
}

/// Where a replay stopped: the operation's index and why.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("operation {index}: {refusal}")]
pub struct ReplayStopped {
    pub index: usize,
    pub refusal: OpRefusal,
}

impl PlanSequence {
    /// The same sequence on the paper moved by `v`. Exchanging the sides
    /// starts the sheet the other side up.
    pub fn transformed(&self, v: Variant) -> PlanSequence {
        PlanSequence {
            start: match (self.start, v.swapped) {
                (StartSide::Front, true) => StartSide::Back,
                (StartSide::Back, true) => StartSide::Front,
                (start, false) => start,
            },
            ops: self.ops.iter().map(|op| op.transformed(v)).collect(),
        }
    }

    /// Every state from the blank sheet on, one per operation after it.
    pub fn replay(&self, sheet: Sheet) -> Result<Vec<State>, ReplayStopped> {
        let blank = State::flat(sheet, self.start).map_err(|r| ReplayStopped {
            index: 0,
            refusal: OpRefusal::Refused(r.code()),
        })?;
        let mut states = vec![blank];
        for (index, op) in self.ops.iter().enumerate() {
            let Some(last) = states.last() else {
                break;
            };
            let next = op
                .apply(last)
                .map_err(|refusal| ReplayStopped { index, refusal })?;
            states.push(next);
        }
        Ok(states)
    }
}
