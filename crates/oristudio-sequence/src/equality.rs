//! When two states are the same folded form (spec 6.2, "State equality").
//!
//! The engine numbers faces, edges and vertices by history, and splits a
//! crease wherever a later line crosses it, so two routes to one form agree
//! on no id and not always on the crease edges. Everything here reads the
//! sheet: creases as maximal straight runs of one kind ([`runs`]), and the
//! layer order as FOLD `faceOrders` signs between pairs of sheet points whose
//! images coincide, which depend on neither face numbering, nor how the
//! faces are cut, nor which face is the root.
//!
//! [`FormKey`] is the hashable part (sheet and folded runs, no layers) for a
//! visited set; [`same_form`] is the full comparison.

use std::collections::BTreeMap;

use oristudio_fold::anchor::SheetSegment;
use oristudio_fold::numerics::MIN_FEATURE;
use oristudio_fold::witness::on_front_side;
use oristudio_fold::{CreaseKind, CreaseMark, FaceId, Isometry, Letter, State};
use oristudio_geometry::{Line, LineIndex, TOL, convex};

use crate::symmetry::Variant;

type Point = [f64; 2];

/// What a comparison ignores besides ids and face decomposition.
#[derive(Debug, Clone, Copy)]
pub enum Mode<'a> {
    /// The backwards search: flat creases, crease marks and the view
    /// (rotation and turn-over) are ignored.
    Search,
    /// The final proof (spec 6.6): only the view is ignored, except that a
    /// flat crease or crease mark along one of `allowed` (the helper creases
    /// and pinches a plan records) may be in either state alone.
    Replay { allowed: &'a [SheetSegment] },
}

/// The first thing found that tells two states apart. `first` and `second`
/// are what each state has there, in the order [`same_form`] was given them.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum FormDifference {
    #[error("the sheets differ")]
    Sheet,
    /// A run of crease in one state that the other does not have whole:
    /// what each has at a point inside it (none: no crease there).
    #[error("the crease run {a:?}-{b:?} is {first:?} in the first state, {second:?} in the second")]
    Crease {
        a: Point,
        b: Point,
        first: Option<CreaseKind>,
        second: Option<CreaseKind>,
    },
    #[error("the {letter:?} crease mark {a:?}-{b:?} is only in the {} state", if *.in_first { "first" } else { "second" })]
    Mark {
        a: Point,
        b: Point,
        letter: Letter,
        in_first: bool,
    },
    /// Two layers at sheet points whose images coincide: whether the paper
    /// at `at[0]` lies on the front side of the paper at `at[1]`, in each
    /// state (none: the two points are not an ordered pair there).
    #[error(
        "the layers at {at:?} are ordered {first:?} in the first state, {second:?} in the second"
    )]
    Layers {
        at: [Point; 2],
        first: Option<bool>,
        second: Option<bool>,
    },
}

/// A maximal straight stretch of creases of one kind, end points on the
/// sheet: a crease split at a vertex in one state and whole in another is
/// one run in both.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Run {
    pub a: Point,
    pub b: Point,
    pub kind: CreaseKind,
}

impl Run {
    fn same(&self, other: &Run) -> bool {
        self.kind == other.kind
            && ((near(self.a, other.a) && near(self.b, other.b))
                || (near(self.a, other.b) && near(self.b, other.a)))
    }

    /// A point inside the run that is not its middle, where a symmetric
    /// pattern often has a vertex.
    fn probe(&self) -> Point {
        SheetSegment::new(self.a, self.b).at(0.382)
    }
}

/// The state's creases that `keep` accepts, merged into runs, in a fixed
/// order.
pub fn runs(state: &State, keep: impl Fn(CreaseKind) -> bool) -> Vec<Run> {
    let vertices = state.vertices();
    let mut lines = LineIndex::new(TOL);
    type Stretch = (f64, Point, f64, Point);
    let mut groups: BTreeMap<(usize, CreaseKind), Vec<Stretch>> = BTreeMap::new();
    for crease in state.creases() {
        if !keep(crease.kind) {
            continue;
        }
        let [a, b] = crease.vertices.map(|v| vertices[v.0 as usize]);
        let Some(line) = Line::from_points(a, b) else {
            continue;
        };
        let (id, _) = lines.insert(line);
        let line = lines.get(id);
        let (ta, tb) = (line.parameter(a), line.parameter(b));
        let stretch = if ta <= tb {
            (ta, a, tb, b)
        } else {
            (tb, b, ta, a)
        };
        groups.entry((id, crease.kind)).or_default().push(stretch);
    }
    let mut out = Vec::new();
    for ((_, kind), mut stretches) in groups {
        stretches.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut current: Option<Stretch> = None;
        for s in stretches {
            current = match current {
                Some(c) if s.0 <= c.2 + TOL => {
                    Some(if s.2 > c.2 { (c.0, c.1, s.2, s.3) } else { c })
                }
                Some(c) => {
                    out.push(Run {
                        a: c.1,
                        b: c.3,
                        kind,
                    });
                    Some(s)
                }
                None => Some(s),
            };
        }
        if let Some(c) = current {
            out.push(Run {
                a: c.1,
                b: c.3,
                kind,
            });
        }
    }
    out.sort_by_key(|r| (r.kind, quantum(r.a), quantum(r.b)));
    out
}

/// The hashable part of a form: the sheet and the folded runs with their
/// letters. It leaves out the layer order, so states with one key may still
/// differ; a visited set confirms a hit with [`same_form`]. Equal forms can,
/// rarely, round to different keys at a quantum boundary, which costs a
/// revisit and never a wrong match.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FormKey(Vec<(Option<CreaseKind>, [i64; 2], [i64; 2])>);

impl FormKey {
    pub fn of(state: &State) -> FormKey {
        FormKey::moved(state, |p| p, |kind| kind)
    }

    /// The key of `state` moved by a sheet symmetry, read off `state`
    /// without building the moved state: every run's ends mapped by `v`,
    /// and the letters swapped with the sides.
    pub fn of_image(state: &State, v: Variant) -> FormKey {
        let swap = |kind: CreaseKind| match (kind, v.swapped) {
            (CreaseKind::Folded(Letter::Mountain), true) => CreaseKind::Folded(Letter::Valley),
            (CreaseKind::Folded(Letter::Valley), true) => CreaseKind::Folded(Letter::Mountain),
            (kind, _) => kind,
        };
        FormKey::moved(state, |p| v.point(p), swap)
    }

    fn moved(
        state: &State,
        point: impl Fn(Point) -> Point,
        kind: impl Fn(CreaseKind) -> CreaseKind,
    ) -> FormKey {
        let mut parts: Vec<(Option<CreaseKind>, [i64; 2], [i64; 2])> = state
            .sheet()
            .outline()
            .iter()
            .map(|&p| (None, quantum(p), [0, 0]))
            .collect();
        let mut folded: Vec<_> = runs(state, CreaseKind::is_folded)
            .into_iter()
            .map(|r| {
                let (a, b) = (quantum(point(r.a)), quantum(point(r.b)));
                let (a, b) = if a <= b { (a, b) } else { (b, a) };
                (Some(kind(r.kind)), a, b)
            })
            .collect();
        folded.sort();
        parts.extend(folded);
        FormKey(parts)
    }
}

/// Whether `first` and `second` are one folded form under `mode`; if not,
/// the first difference found.
pub fn same_form(first: &State, second: &State, mode: Mode<'_>) -> Result<(), FormDifference> {
    let (s, t) = (first.sheet().outline(), second.sheet().outline());
    if s.len() != t.len() || s.iter().zip(t).any(|(&p, &q)| !near(p, q)) {
        return Err(FormDifference::Sheet);
    }
    creases(first, second, CreaseKind::is_folded, &[])?;
    if let Mode::Replay { allowed } = mode {
        creases(first, second, is_flat, allowed)?;
        marks(first, second, allowed)?;
    }
    layers(first, second, false, |_| true)?;
    layers(second, first, true, |_| true)
}

/// Whether `second` orders every overlapping pair of `first`'s faces that
/// `keep` accepts as `first` does, read as [`same_form`] reads it. A fold
/// that leaves those faces in place keeps their order, so a parent that
/// fails this against the child cannot land on it.
pub fn same_layers_of(
    first: &State,
    second: &State,
    keep: impl Fn(FaceId) -> bool,
) -> Result<(), FormDifference> {
    layers(first, second, false, keep)
}

fn is_flat(kind: CreaseKind) -> bool {
    matches!(kind, CreaseKind::Flat(_))
}

fn creases(
    first: &State,
    second: &State,
    keep: impl Fn(CreaseKind) -> bool + Copy,
    allowed: &[SheetSegment],
) -> Result<(), FormDifference> {
    let left = less(runs(first, keep), allowed);
    let right = less(runs(second, keep), allowed);
    let kind_at = |state: &State, p: Point| state.crease_at(p).map(|c| c.kind);
    if let Some(r) = left.iter().find(|r| !right.iter().any(|s| r.same(s))) {
        return Err(FormDifference::Crease {
            a: r.a,
            b: r.b,
            first: Some(r.kind),
            second: kind_at(second, r.probe()),
        });
    }
    if let Some(r) = right.iter().find(|r| !left.iter().any(|s| r.same(s))) {
        return Err(FormDifference::Crease {
            a: r.a,
            b: r.b,
            first: kind_at(first, r.probe()),
            second: Some(r.kind),
        });
    }
    Ok(())
}

/// The runs less every part that lies along an allowed segment.
fn less(runs: Vec<Run>, allowed: &[SheetSegment]) -> Vec<Run> {
    if allowed.is_empty() {
        return runs;
    }
    let mut out = Vec::new();
    for run in runs {
        let Some(line) = Line::from_points(run.a, run.b) else {
            continue;
        };
        let (ta, tb) = (line.parameter(run.a), line.parameter(run.b));
        let mut pieces = vec![(ta.min(tb), ta.max(tb))];
        for segment in allowed {
            if line.distance_to_point(segment.a) > TOL || line.distance_to_point(segment.b) > TOL {
                continue;
            }
            let (sa, sb) = (line.parameter(segment.a), line.parameter(segment.b));
            let (lo, hi) = (sa.min(sb), sa.max(sb));
            pieces = pieces
                .into_iter()
                .flat_map(|(x, y)| [(x, y.min(lo)), (x.max(hi), y)])
                .filter(|(x, y)| y - x > TOL)
                .collect();
        }
        out.extend(pieces.into_iter().map(|(x, y)| Run {
            a: line.point_at(x),
            b: line.point_at(y),
            kind: run.kind,
        }));
    }
    out
}

fn marks(first: &State, second: &State, allowed: &[SheetSegment]) -> Result<(), FormDifference> {
    let along = |mark: &CreaseMark| {
        allowed.iter().any(|s| {
            Line::from_points(s.a, s.b).is_some_and(|line| {
                let (lo, hi) = {
                    let (x, y) = (line.parameter(s.a), line.parameter(s.b));
                    (x.min(y) - TOL, x.max(y) + TOL)
                };
                [mark.a, mark.b].iter().all(|&p| {
                    line.distance_to_point(p) <= TOL && (lo..=hi).contains(&line.parameter(p))
                })
            })
        })
    };
    let same = |m: &CreaseMark, n: &CreaseMark| {
        m.letter == n.letter
            && ((near(m.a, n.a) && near(m.b, n.b)) || (near(m.a, n.b) && near(m.b, n.a)))
    };
    for (these, those, in_first) in [
        (first.crease_marks(), second.crease_marks(), true),
        (second.crease_marks(), first.crease_marks(), false),
    ] {
        if let Some(m) = these
            .iter()
            .find(|m| !along(m) && !those.iter().any(|n| same(m, n)))
        {
            return Err(FormDifference::Mark {
                a: m.a,
                b: m.b,
                letter: m.letter,
                in_first,
            });
        }
    }
    Ok(())
}

/// Every overlapping pair of `from`'s faces, read in `to` at a pair of sheet
/// points whose images coincide. `swapped` when `from` is the second state.
fn layers(
    from: &State,
    to: &State,
    swapped: bool,
    keep: impl Fn(FaceId) -> bool,
) -> Result<(), FormDifference> {
    for (pair, _) in from.order().pairs() {
        let [f, g] = pair.faces();
        if !keep(f) || !keep(g) {
            continue;
        }
        let (Some(fi), Some(gi), Some(tf), Some(tg)) = (
            from.face_image(f),
            from.face_image(g),
            from.isometry(f),
            from.isometry(g),
        ) else {
            continue;
        };
        let Some(read) = read_overlap([fi, gi], [tf, tg], to) else {
            continue;
        };
        let here = side(from, f, g);
        let there = read.faces.and_then(|[ff, gg]| side(to, ff, gg));
        if here != there {
            let (first, second) = if swapped {
                (there, here)
            } else {
                (here, there)
            };
            return Err(FormDifference::Layers {
                at: read.at,
                first,
                second,
            });
        }
    }
    Ok(())
}

/// Two overlapping faces read in another state: a sheet point in each whose
/// images coincide, and the other state's faces there when it holds both
/// points and still stacks them together.
pub(crate) struct OverlapRead {
    pub at: [Point; 2],
    pub faces: Option<[FaceId; 2]>,
}

/// Read two faces, by their images and isometries, in `to` at the first point
/// of their overlap that lies inside a face of `to` on both sheets. None when
/// the images do not overlap.
pub(crate) fn read_overlap(
    images: [&[Point]; 2],
    isometries: [Isometry; 2],
    to: &State,
) -> Option<OverlapRead> {
    let overlap = convex::clip(images[0], images[1]);
    let centre = convex::centroid(&overlap)?;
    // A flat crease the other state has and this one does not can run
    // through the centre and every point halfway to a vertex (a grid of
    // flat creases, or the diagonals of a symmetric overlap), so points
    // just off the centre are tried after them.
    let nudged = [1e-3, 1e-2].into_iter().flat_map(|r| {
        (0..8).map(move |k| {
            let angle = f64::from(k) * std::f64::consts::FRAC_PI_4 + 0.3;
            [centre[0] + r * angle.cos(), centre[1] + r * angle.sin()]
        })
    });
    let probes = std::iter::once(centre)
        .chain(
            overlap
                .iter()
                .map(|v| [(centre[0] + v[0]) / 2.0, (centre[1] + v[1]) / 2.0]),
        )
        .chain(nudged.filter(|&q| convex::contains_point(&overlap, q, TOL)));
    let on_sheets = |p: Point| isometries.map(|t| t.inverse().apply(p));
    for p in probes {
        let at = on_sheets(p);
        let (Some(ff), Some(gg)) = (to.face_at(at[0]), to.face_at(at[1])) else {
            continue;
        };
        let faces = match [to.image_of(at[0]), to.image_of(at[1])] {
            [Some(x), Some(y)] if (x[0] - y[0]).hypot(x[1] - y[1]) <= MIN_FEATURE => Some([ff, gg]),
            _ => None,
        };
        return Some(OverlapRead { at, faces });
    }
    Some(OverlapRead {
        at: on_sheets(centre),
        faces: None,
    })
}

/// Whether `f` lies on `g`'s front side: FOLD's `faceOrders` sign, the same
/// from either root.
pub(crate) fn side(state: &State, f: FaceId, g: FaceId) -> Option<bool> {
    if f == g {
        return None;
    }
    Some(on_front_side(state.above(f, g)?, state.front_up(g)?))
}

fn near(p: Point, q: Point) -> bool {
    (p[0] - q[0]).hypot(p[1] - q[1]) <= TOL
}

fn quantum(p: Point) -> [i64; 2] {
    p.map(|x| (x * 1e7).round() as i64)
}
