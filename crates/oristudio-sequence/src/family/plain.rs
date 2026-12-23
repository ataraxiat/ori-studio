//! Family 1: valley and mountain folds through all or some layers.
//!
//! **Propose** (spec R1). A last plain fold left folded creases along one
//! line of the folded model and a flap hinged on it. So the lines proposed
//! are the model-frame lines of the child's folded creases, each once, and
//! for each side the flaps the engine finds there.
//!
//! **Undo.** The engine's own inverse first: a plain fold along the line
//! that moves a flap, unfolds some of the creases on it and creates none,
//! which is how the engine unfolds (`oristudio-fold`'s golden test g10), or
//! creates them only along the pattern's `F` lines. A finished form read
//! from a crease pattern has no crease along those lines (plan decision
//! 18), yet a fold that opens a crease leaves it flat, so an undo that
//! refolds paper along an `F` line creases it there. A
//! book fold, which turns layers over along a line that already holds
//! creases, refolds some of them as it unfolds others, and so does its
//! inverse. A flap the engine will not unfold that way (one tucked under a
//! layer cannot swing out past it) has the creases hinging it on the line
//! opened by a rewrite instead ([`crate::rewrite`]).
//!
//! **Prove.** The forward plain fold, its line taken into the parent's frame
//! through the sheet points of a crease on it, must land a state of the
//! child's form. Its moving side is where the unfolded flap lies in the
//! parent; its seed names that flap (by its faces, by everything on the
//! side, or by the top layers at it); it lands on top, or tucked just under
//! or over the layer the flap touches in the child.

use oristudio_fold::anchor::SheetSegment;
use oristudio_fold::{
    CollapseCrease, CollapseTo, CompletionLimits, Direction, EdgeId, FaceId, Flap, Isometry,
    Placement, PlainFold, Seed, Side, State,
};
use oristudio_geometry::{Line, TOL};

use crate::equality::{Mode, same_form};
use crate::family::{Candidate, FoldLine, SIDES, explains, flaps, fold_lines};
use crate::plan::MoveFamily;
use crate::prove::{Forward, prove};
use crate::rewrite::rewrite;

type Point = [f64; 2];

/// At most this many parents per rewrite, and layers per depth seed.
const CAP: usize = 8;

const DIRECTIONS: [Direction; 2] = [Direction::Valley, Direction::Mountain];

/// Three points not on one line: two isometries that agree on them agree.
const PROBES: [Point; 3] = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]];

/// A parent before its proof, and the child's sheet points of the paper the
/// undo moved.
struct Undone {
    parent: State,
    moved: Vec<Point>,
    line: [Point; 2],
}

/// Every proven plain fold that ends at `child`, in a fixed order: by line
/// (in the child's crease order), side, then flap.
pub fn candidates(child: &State, flat: &[SheetSegment]) -> Vec<Candidate> {
    candidates_on(child, fold_lines(child), flat)
}

/// The candidates on these of the child's fold lines.
pub(crate) fn candidates_on(
    child: &State,
    lines: Vec<FoldLine>,
    flat: &[SheetSegment],
) -> Vec<Candidate> {
    let mut found: Vec<Candidate> = Vec::new();
    for fold_line in lines {
        for side in SIDES {
            for undone in undo(child, &fold_line, side, flat) {
                if same_form(&undone.parent, child, Mode::Search).is_ok()
                    || found
                        .iter()
                        .any(|c| same_form(&c.parent, &undone.parent, Mode::Search).is_ok())
                {
                    continue;
                }
                if let Some(candidate) = proven(child, &undone) {
                    found.push(candidate);
                }
            }
        }
    }
    found
}

/// The parents an unfold along the line on `side` gives: each flap alone
/// and all together, and a rewrite for each flap the engine will not unfold.
fn undo(child: &State, fold_line: &FoldLine, side: Side, flat: &[SheetSegment]) -> Vec<Undone> {
    let flaps = flaps(child, &fold_line.line, side);
    let mut undone = Vec::new();
    for flap in &flaps {
        let unfolded = unfold(child, fold_line, side, vec![flap.witness], flat);
        if unfolded.is_empty() {
            undone.extend(rewritten(child, fold_line, flap));
        }
        undone.extend(unfolded);
    }
    if flaps.len() > 1 {
        undone.extend(unfold(
            child,
            fold_line,
            side,
            flaps.iter().map(|f| f.witness).collect(),
            flat,
        ));
    }
    undone
}

/// The plain folds along the line that move the flaps at `at`, unfold, and
/// create nothing off the `flat` lines.
fn unfold(
    child: &State,
    fold_line: &FoldLine,
    side: Side,
    at: Vec<Point>,
    flat: &[SheetSegment],
) -> Vec<Undone> {
    DIRECTIONS
        .iter()
        .filter_map(|&direction| {
            let op = PlainFold::new(fold_line.line, side, direction)
                .with_seed(Seed::Flaps { at: at.clone() });
            let folded = child.fold(&op).ok()?;
            let report = &folded.report;
            let undoes = !report.unfolded.is_empty()
                && report
                    .created
                    .iter()
                    .all(|&id| along(&folded.state, id, flat));
            undoes.then(|| Undone {
                moved: report
                    .analysis
                    .moving
                    .iter()
                    .filter_map(|&f| child.face_witness(f))
                    .collect(),
                parent: folded.state,
                line: fold_line.sheet,
            })
        })
        .collect()
}

/// Whether the crease `id` of `state` lies wholly along the union of
/// `lines`.
fn along(state: &State, id: EdgeId, lines: &[SheetSegment]) -> bool {
    let Some(crease) = state.creases().iter().find(|c| c.id == id) else {
        return false;
    };
    let [a, b] = crease.vertices.map(|v| state.vertices()[v.0 as usize]);
    let Some(line) = Line::from_points(a, b) else {
        return false;
    };
    let mut spans: Vec<[f64; 2]> = lines
        .iter()
        .filter(|l| line.distance_to_point(l.a) <= TOL && line.distance_to_point(l.b) <= TOL)
        .map(|l| {
            let (s, t) = (line.parameter(l.a), line.parameter(l.b));
            [s.min(t), s.max(t)]
        })
        .collect();
    spans.sort_by(|x, y| x[0].total_cmp(&y[0]));
    let (s, t) = (line.parameter(a), line.parameter(b));
    let mut reach = s.min(t);
    for [from, to] in spans {
        if from > reach + TOL {
            break;
        }
        reach = reach.max(to);
    }
    reach >= s.max(t) - TOL
}

/// The parents with the flap's hinge creases on the line opened, each with
/// the child's paper the rewrite turned against the root's.
fn rewritten(child: &State, fold_line: &FoldLine, flap: &Flap) -> Vec<Undone> {
    let changes: Vec<CollapseCrease> = child
        .creases()
        .iter()
        .filter(|c| fold_line.creases.contains(&c.id))
        .filter_map(|c| {
            let [a, b] = c.vertices.map(|v| child.vertices()[v.0 as usize]);
            let hinged = child
                .faces_holding_segment(&SheetSegment::new(a, b))
                .iter()
                .any(|f| flap.faces.contains(f));
            hinged.then_some(CollapseCrease {
                a,
                b,
                to: CollapseTo::Open,
                angle: None,
            })
        })
        .collect();
    if changes.is_empty() {
        return Vec::new();
    }
    let Ok(rewritten) = rewrite(child, &changes, CAP, &CompletionLimits::default()) else {
        return Vec::new();
    };
    rewritten
        .parents
        .into_iter()
        .map(|parent| Undone {
            moved: moved(child, &parent),
            parent,
            line: fold_line.sheet,
        })
        .collect()
}

/// The sheet points of the child's faces that `parent` holds elsewhere
/// against the child's root face.
fn moved(child: &State, parent: &State) -> Vec<Point> {
    let motion = |f: FaceId| -> Option<Isometry> {
        let w = child.face_witness(f)?;
        let held = parent.isometry(parent.face_at(w)?)?;
        Some(held.after(&child.isometry(f)?.inverse()))
    };
    let Some(still) = motion(child.root()) else {
        return Vec::new();
    };
    child
        .faces()
        .iter()
        .filter(|f| motion(f.id).is_none_or(|m| m.distance_on(&still, PROBES) > TOL))
        .filter_map(|f| child.face_witness(f.id))
        .collect()
}

/// The first forward plain fold that takes the parent to the child.
fn proven(child: &State, undone: &Undone) -> Option<Candidate> {
    let parent = &undone.parent;
    let [a, b] = undone.line.map(|p| parent.resolve_point(p));
    let line = Line::from_points(a?, b?)?;
    let first = *undone.moved.first()?;
    let side = Side::of_point(&line, parent.resolve_point(first)?)?;
    for op in forward_ops(child, parent, line, side, &undone.moved) {
        if let Ok(proven) = prove(parent, &Forward::Plain(op), child, CAP) {
            return Some(Candidate {
                family: match &proven.forward {
                    Forward::Plain(op) if op.direction == Direction::Mountain => {
                        MoveFamily::Mountain
                    }
                    _ => MoveFamily::Valley,
                },
                explains: explains(parent, child),
                parent: undone.parent.clone(),
                forward: proven.forward,
            });
        }
    }
    None
}

/// The forward folds worth trying, cheapest and likeliest first.
fn forward_ops(
    child: &State,
    parent: &State,
    line: Line,
    side: Side,
    moved: &[Point],
) -> Vec<PlainFold> {
    let mut seeds = vec![Seed::Flaps { at: moved.to_vec() }, Seed::All];
    if let Some(&at) = moved.first() {
        let stack = parent
            .resolve_point(at)
            .and_then(|p| parent.stack_at(p))
            .map_or(1, |s| s.len());
        seeds.extend((1..=stack.min(CAP)).map(|layers| Seed::Depth { at, layers }));
    }
    let mut placements = vec![Placement::OnTop];
    placements.extend(tucks(child, moved));
    let mut ops = Vec::new();
    for placement in &placements {
        for seed in &seeds {
            for direction in DIRECTIONS {
                ops.push(
                    PlainFold::new(line, side, direction)
                        .with_seed(seed.clone())
                        .with_placement(placement.clone()),
                );
            }
        }
    }
    ops
}

/// Where a tuck would put the moved paper: just under the layer above it in
/// the child, or just over the layer below, when that layer did not move.
fn tucks(child: &State, moved: &[Point]) -> Vec<Placement> {
    let Some(&at) = moved.first() else {
        return Vec::new();
    };
    let (Some(face), Some(stack)) = (
        child.face_at(at),
        child.resolve_point(at).and_then(|p| child.stack_at(p)),
    ) else {
        return Vec::new();
    };
    let Some(i) = stack.iter().position(|&f| f == face) else {
        return Vec::new();
    };
    let moving: Vec<_> = moved.iter().filter_map(|&p| child.face_at(p)).collect();
    let still = |f: &&FaceId| !moving.contains(f);
    let witness = |f: FaceId| child.face_witness(f);
    let mut out = Vec::new();
    if let Some(above) = i.checked_sub(1).and_then(|k| stack.get(k)).filter(still) {
        out.extend(witness(*above).map(|at| Placement::Under { at }));
    }
    if let Some(below) = stack.get(i + 1).filter(still) {
        out.extend(witness(*below).map(|at| Placement::Over { at }));
    }
    out
}
