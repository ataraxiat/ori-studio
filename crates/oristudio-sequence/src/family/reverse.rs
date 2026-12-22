//! Family 2: inside and outside reverse folds.
//!
//! **Signature** (read from the engine's forward moves, kept as tests in
//! `tests/family_reverse.rs`). Every crease a reverse fold adds lies on its
//! line ℓ, where the tip is hinged to the paper that stays. The creases it
//! turns M↔V are the spine the flap opened along, all on one line of the
//! folded tip. Nothing unfolds or refolds. Of a multi-layer flap's spine
//! only the creases across the opening turn: the rest keep their letter.
//!
//! **Propose** (spec R1). A last reverse fold shows as a folded line of the
//! child, a flap hinged on it (one the engine finds for a fold there), and
//! a line of the flap's folded creases some of which turned. Which ones is
//! not always visible at ℓ: the spine may cross ℓ (its piece in the tip
//! then has the other letter from the piece that stayed, straight on across
//! the hinge's end) or lie wholly inside the tip, as an opening the engine
//! chose along another of the flap's lines. So the turned sets proposed are
//! read from the flap's lines in runs (see [`spines`]), fixed where a hinge
//! end shows the turn and tried both ways where nothing does.
//!
//! **Undo** (spec R2). A rewrite ([`crate::rewrite`]) that opens the hinges
//! and turns each proposed set back.
//!
//! **Prove.** The engine's reverse fold of each parent, both kinds: ℓ taken
//! into the parent's frame through a hinge's sheet ends, the tip named by
//! its flaps' sheet points (or every layer on its side), every opening and
//! order the engine asks about answered by [`crate::prove`].

use std::collections::BTreeSet;

use oristudio_fold::{
    CollapseCrease, CollapseTo, CompletionLimits, Crease, CreaseKind, EdgeId, FaceId, Flap, Letter,
    ReverseChoices, ReverseFold, ReverseKind, Seed, Side, State, VertexId,
};
use oristudio_geometry::{Line, LineIndex, TOL};

use crate::equality::{Mode, same_form};
use crate::family::{Candidate, FoldLine, SIDES, explains, flaps, fold_lines, length};
use crate::plan::MoveFamily;
use crate::prove::{Forward, prove};
use crate::rewrite::{CreaseFaces, rewrite};

type Point = [f64; 2];

/// At most this many parents per rewrite, and answers per question a
/// reverse fold asks.
const CAP: usize = 8;

/// At most this many runs of a line that may turn or not are tried in every
/// combination.
const FREE_RUNS: usize = 3;

const KINDS: [ReverseKind; 2] = [ReverseKind::Inside, ReverseKind::Outside];

/// A reverse fold read off the child: its tip, hinged on one folded line.
struct Tip {
    /// One sheet point per flap of the tip.
    witnesses: Vec<Point>,
    /// The creases on the line that join the tip to the paper that stays.
    hinges: Vec<EdgeId>,
    /// The longest hinge, by its sheet ends: what names ℓ in the parent.
    sheet: [Point; 2],
    /// The sets of the tip's creases the move may have turned.
    spines: Vec<Vec<EdgeId>>,
}

/// Every proven reverse fold that ends at `child`, in a fixed order: by line
/// (in the child's crease order), side, tip, turned set, then parent.
pub fn candidates(child: &State) -> Vec<Candidate> {
    let faces = CreaseFaces::new(child);
    let mut found: Vec<Candidate> = Vec::new();
    for fold_line in fold_lines(child) {
        for side in SIDES {
            for tip in tips(child, &faces, &fold_line, side) {
                for parent in tip.spines.iter().flat_map(|spine| undo(child, &tip, spine)) {
                    if same_form(&parent, child, Mode::Search).is_ok()
                        || found
                            .iter()
                            .any(|c| same_form(&c.parent, &parent, Mode::Search).is_ok())
                    {
                        continue;
                    }
                    if let Some(candidate) = proven(child, parent, &tip) {
                        found.push(candidate);
                    }
                }
            }
        }
    }
    found
}

/// The tips hinged on the line from `side`: each flap the engine finds
/// there, and every flap that may have turned creases together (a reverse
/// fold whose tip holds several flaps opens each on its own).
fn tips(child: &State, faces: &CreaseFaces, fold_line: &FoldLine, side: Side) -> Vec<Tip> {
    let flaps = flaps(child, &fold_line.line, side);
    let (mut tips, mut opening) = (Vec::new(), Vec::new());
    for flap in &flaps {
        if let Some(found) = tip(child, faces, fold_line, &[flap]) {
            tips.push(found);
            opening.push(flap);
        }
    }
    if opening.len() > 1 {
        tips.extend(tip(child, faces, fold_line, &opening));
    }
    tips
}

/// The tip of these flaps, when they are hinged on the line and some of
/// their creases may have turned there.
fn tip(child: &State, faces: &CreaseFaces, fold_line: &FoldLine, flaps: &[&Flap]) -> Option<Tip> {
    let in_tip: BTreeSet<FaceId> = flaps.iter().flat_map(|f| f.faces.clone()).collect();
    let hinges: Vec<&Crease> = child
        .creases()
        .iter()
        .filter(|c| fold_line.creases.contains(&c.id))
        .filter(|c| faces.of(c).iter().filter(|f| in_tip.contains(f)).count() == 1)
        .collect();
    let sheet = hinges
        .iter()
        .map(|c| ends(child, c))
        .max_by(|a, b| length(*a).total_cmp(&length(*b)))?;
    let spines = spines(child, faces, &in_tip, &hinges);
    (!spines.is_empty()).then(|| Tip {
        witnesses: flaps.iter().map(|f| f.witness).collect(),
        hinges: hinges.iter().map(|c| c.id).collect(),
        sheet,
        spines,
    })
}

/// The sets of the tip's creases the move may have turned. On each line of
/// the tip's folded creases, a run of them joined end to end through inside
/// vertices where only two of them meet turns whole or not at all (such a
/// vertex keeps M − V only when both turn). Where three or more meet, a
/// mountain and a valley of them may turn and leave the rest, so the runs
/// end there. Where a run reaches the inside end of a hinge and the hinges'
/// opening leaves only it and a crease of the paper that stays, straight on
/// from it on the sheet, the two were one crease before the move: the run
/// must turn when their letters differ and must not when they agree. Other
/// runs may turn or not, each subset of at most [`FREE_RUNS`] of them tried.
fn spines(
    child: &State,
    faces: &CreaseFaces,
    in_tip: &BTreeSet<FaceId>,
    hinges: &[&Crease],
) -> Vec<Vec<EdgeId>> {
    let inside = |c: &Crease| faces.of(c).iter().all(|f| in_tip.contains(f));
    let hinge_ends: BTreeSet<VertexId> = hinges.iter().flat_map(|c| c.vertices).collect();
    let mut index = LineIndex::new(TOL);
    let mut lines: Vec<Vec<&Crease>> = Vec::new();
    for crease in child.creases() {
        if !crease.kind.is_folded() || !inside(crease) {
            continue;
        }
        let Some(line) = child.crease_line(crease.id) else {
            continue;
        };
        let (id, new) = index.insert(line);
        if new {
            lines.push(Vec::new());
        }
        if let Some(on_line) = lines.get_mut(id) {
            on_line.push(crease);
        }
    }
    let border: BTreeSet<VertexId> = child
        .creases()
        .iter()
        .filter(|c| matches!(c.kind, CreaseKind::Border))
        .flat_map(|c| c.vertices)
        .collect();
    let hinge_ids: Vec<EdgeId> = hinges.iter().map(|c| c.id).collect();
    let verdict = |t: &Crease, v: VertexId| -> Option<bool> {
        if !hinge_ends.contains(&v) || border.contains(&v) {
            return None;
        }
        let rest: Vec<&Crease> = child
            .creases()
            .iter()
            .filter(|c| c.kind.is_folded() && c.vertices.contains(&v) && !hinge_ids.contains(&c.id))
            .collect();
        match rest.as_slice() {
            [a, b] => {
                let stays = if a.id == t.id { b } else { a };
                (!inside(stays) && straight(child, v, t, stays)).then(|| letter(stays) != letter(t))
            }
            _ => None,
        }
    };
    let joins = |v: &VertexId| !hinge_ends.contains(v) && !border.contains(v);
    let mut out = Vec::new();
    for on_line in &lines {
        let (mut must, mut may) = (Vec::new(), Vec::new());
        for run in runs(on_line, joins) {
            let mut verdicts = run
                .iter()
                .flat_map(|t| t.vertices.into_iter().filter_map(|v| verdict(t, v)));
            match verdicts.next() {
                Some(true) => must.extend(run.iter().map(|c| c.id)),
                Some(false) => {}
                None => may.push(run),
            }
        }
        let free = may.len().min(FREE_RUNS);
        for mask in 0..1usize << free {
            let mut turned = must.clone();
            for (k, run) in may.iter().take(free).enumerate() {
                if mask & (1 << k) != 0 {
                    turned.extend(run.iter().map(|c| c.id));
                }
            }
            if !turned.is_empty() {
                out.push(turned);
            }
        }
    }
    out
}

/// The creases of one line joined end to end through the vertices `joins`
/// accepts where exactly two of them meet, in crease order.
fn runs<'a>(on_line: &[&'a Crease], joins: impl Fn(&VertexId) -> bool) -> Vec<Vec<&'a Crease>> {
    let pair = |v: &VertexId| on_line.iter().filter(|c| c.vertices.contains(v)).count() == 2;
    let mut runs: Vec<Vec<&Crease>> = Vec::new();
    for &crease in on_line {
        let joined: Vec<usize> = (0..runs.len())
            .filter(|&k| {
                runs[k].iter().any(|c| {
                    c.vertices
                        .iter()
                        .any(|v| crease.vertices.contains(v) && joins(v) && pair(v))
                })
            })
            .collect();
        let mut run = vec![crease];
        for &k in joined.iter().rev() {
            run.extend(runs.remove(k));
        }
        run.sort_by_key(|c| c.id);
        runs.push(run);
    }
    runs.sort_by_key(|run| run.first().map(|c| c.id));
    runs
}

/// The parents with the hinges opened and the spine turned back.
fn undo(child: &State, tip: &Tip, spine: &[EdgeId]) -> Vec<State> {
    let change = |id: &EdgeId, to: CollapseTo| {
        let crease = child.creases().iter().find(|c| c.id == *id)?;
        let [a, b] = ends(child, crease);
        Some(CollapseCrease {
            a,
            b,
            to,
            angle: None,
        })
    };
    let changes: Vec<CollapseCrease> = tip
        .hinges
        .iter()
        .filter_map(|id| change(id, CollapseTo::Open))
        .chain(spine.iter().filter_map(|id| {
            let crease = child.creases().iter().find(|c| c.id == *id)?;
            change(
                id,
                match letter(crease)? {
                    Letter::Mountain => CollapseTo::Valley,
                    Letter::Valley => CollapseTo::Mountain,
                },
            )
        }))
        .collect();
    rewrite(child, &changes, CAP, &CompletionLimits::default())
        .map(|r| r.parents)
        .unwrap_or_default()
}

/// The first reverse fold of `parent` that lands on the child.
fn proven(child: &State, parent: State, tip: &Tip) -> Option<Candidate> {
    let [a, b] = tip.sheet.map(|p| parent.resolve_point(p));
    let line = Line::from_points(a?, b?)?;
    let side = Side::of_point(&line, parent.resolve_point(*tip.witnesses.first()?)?)?;
    let anchors = [
        Seed::Flaps {
            at: tip.witnesses.clone(),
        },
        Seed::All,
    ];
    for kind in KINDS {
        for anchor in &anchors {
            let op = ReverseFold {
                line,
                side,
                anchor: anchor.clone(),
                kind,
            };
            let forward = Forward::Reverse(op, ReverseChoices::default());
            if let Ok(proven) = prove(&parent, &forward, child, CAP) {
                return Some(Candidate {
                    family: match kind {
                        ReverseKind::Inside => MoveFamily::InsideReverse,
                        ReverseKind::Outside => MoveFamily::OutsideReverse,
                    },
                    explains: explains(&parent, child),
                    parent,
                    forward: proven.forward,
                });
            }
        }
    }
    None
}

fn letter(crease: &Crease) -> Option<Letter> {
    match crease.kind {
        CreaseKind::Folded(letter) => Some(letter),
        CreaseKind::Flat(_) | CreaseKind::Border => None,
    }
}

fn ends(state: &State, crease: &Crease) -> [Point; 2] {
    crease.vertices.map(|v| state.vertices()[v.0 as usize])
}

fn other_end(crease: &Crease, from: VertexId) -> VertexId {
    let [u, w] = crease.vertices;
    if u == from { w } else { u }
}

/// Whether creases `a` and `b`, both ending at `v`, run on from each other
/// in a straight line on the sheet.
fn straight(state: &State, v: VertexId, a: &Crease, b: &Crease) -> bool {
    let at = state.vertices()[v.0 as usize];
    let away = |c: &Crease| {
        let p = state.vertices()[other_end(c, v).0 as usize];
        let (x, y) = (p[0] - at[0], p[1] - at[1]);
        let n = x.hypot(y);
        [x / n, y / n]
    };
    let (u, w) = (away(a), away(b));
    (u[0] * w[1] - u[1] * w[0]).abs() <= TOL && u[0] * w[0] + u[1] * w[1] < 0.0
}
