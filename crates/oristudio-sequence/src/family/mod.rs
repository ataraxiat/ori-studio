//! Move families (spec 6.2, "Move families, in build order"): each proposes
//! last moves of a child from its folded lines and layers, undoes them to
//! candidate parents, and keeps only the parents a forward move proves.

pub mod plain;
pub mod reverse;

use oristudio_fold::anchor::SheetSegment;
use oristudio_fold::{CreaseKind, Direction, EdgeId, Fix, Flap, PlainFold, Side, State};
use oristudio_geometry::{Line, LineIndex, TOL};

use crate::plan::MoveFamily;
use crate::prove::Forward;

type Point = [f64; 2];

/// A proven last move.
#[derive(Debug, Clone)]
pub struct Candidate {
    pub family: MoveFamily,
    pub parent: State,
    /// Lands on the child from `parent`, with the choices a replay needs.
    pub forward: Forward,
    /// The child's creases the move folds or turns: folded in the child,
    /// and flat, absent or of the other letter in the parent, by their sheet
    /// segments.
    pub explains: Vec<SheetSegment>,
}

/// The families the search can undo, in build order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// Valley and mountain folds through all or some layers.
    Plain,
    /// Inside and outside reverse folds.
    Reverse,
}

impl Family {
    #[cfg(feature = "move-search")]
    pub const ALL: &'static [Family] = &[Family::Plain, Family::Reverse];
    /// None: the build plans by a known base or a guided collapse (spec 8.4).
    #[cfg(not(feature = "move-search"))]
    pub const ALL: &'static [Family] = &[];

    pub fn name(self) -> &'static str {
        match self {
            Family::Plain => "plain",
            Family::Reverse => "reverse",
        }
    }

    /// Every proven last move of this family that ends at `child`, in a
    /// fixed order.
    pub fn candidates(self, child: &State, flat: &[SheetSegment]) -> Vec<Candidate> {
        self.candidates_on(child, fold_lines(child), flat)
    }

    /// The candidates whose fold line holds a crease with its middle on one
    /// of `image`'s segments, in the same order. Every candidate explains a
    /// crease on its own line, so every candidate whose `explains` is
    /// [`same_segments`] as `image` is among them.
    pub fn candidates_along(
        self,
        child: &State,
        image: &[SheetSegment],
        flat: &[SheetSegment],
    ) -> Vec<Candidate> {
        let lines = fold_lines(child)
            .into_iter()
            .filter(|line| {
                line.creases.iter().any(|&id| {
                    let Some(crease) = child.creases().iter().find(|c| c.id == id) else {
                        return false;
                    };
                    let [a, b] = crease.vertices.map(|v| child.vertices()[v.0 as usize]);
                    let middle = SheetSegment::new(a, b).at(0.5);
                    image.iter().any(|s| on_segment(middle, s))
                })
            })
            .collect();
        self.candidates_on(child, lines, flat)
    }

    fn candidates_on(
        self,
        child: &State,
        lines: Vec<FoldLine>,
        flat: &[SheetSegment],
    ) -> Vec<Candidate> {
        match self {
            Family::Plain => plain::candidates_on(child, lines, flat),
            Family::Reverse => reverse::candidates_on(child, lines),
        }
    }
}

/// Whether two sets of segments cover the same paper: each segment's ends
/// and middle lie on the other set, whichever way either is split.
pub fn same_segments(a: &[SheetSegment], b: &[SheetSegment]) -> bool {
    let covered = |these: &[SheetSegment], those: &[SheetSegment]| {
        these.iter().all(|s| {
            [0.01, 0.5, 0.99]
                .iter()
                .all(|&t| those.iter().any(|o| on_segment(s.at(t), o)))
        })
    };
    !a.is_empty() && covered(a, b) && covered(b, a)
}

fn on_segment(p: Point, s: &SheetSegment) -> bool {
    let Some(line) = Line::from_points(s.a, s.b) else {
        return false;
    };
    let (ta, tb) = (line.parameter(s.a), line.parameter(s.b));
    let t = line.parameter(p);
    line.distance_to_point(p) <= TOL && t >= ta.min(tb) - TOL && t <= ta.max(tb) + TOL
}

pub(crate) const SIDES: [Side; 2] = [Side::Positive, Side::Negative];

/// A line of the child's folded creases, in the child's model frame.
pub(crate) struct FoldLine {
    pub(crate) line: Line,
    /// The longest folded crease on it, by its sheet ends: what names the
    /// line in another frame.
    pub(crate) sheet: [Point; 2],
    pub(crate) creases: Vec<EdgeId>,
}

/// The child's folded lines, each once, in the order of their first crease.
pub(crate) fn fold_lines(child: &State) -> Vec<FoldLine> {
    let mut index = LineIndex::new(TOL);
    let mut lines: Vec<FoldLine> = Vec::new();
    for crease in child.creases() {
        if !crease.kind.is_folded() {
            continue;
        }
        let Some(line) = child.crease_line(crease.id) else {
            continue;
        };
        let ends = crease.vertices.map(|v| child.vertices()[v.0 as usize]);
        let (id, new) = index.insert(line);
        if new {
            lines.push(FoldLine {
                line,
                sheet: ends,
                creases: Vec::new(),
            });
        }
        let Some(fold_line) = lines.get_mut(id) else {
            continue;
        };
        fold_line.creases.push(crease.id);
        if length(ends) > length(fold_line.sheet) {
            fold_line.sheet = ends;
        }
    }
    lines
}

/// The flaps on `side` of the line, as the engine finds them: those a fold
/// of the side would move, or when everything would move, the ones it
/// offers to pick from.
pub(crate) fn flaps(child: &State, line: &Line, side: Side) -> Vec<Flap> {
    match child.analyse_fold(&PlainFold::new(*line, side, Direction::Valley)) {
        Ok(analysis) => analysis.flaps,
        Err(refused) => refused
            .fixes
            .into_iter()
            .find_map(|fix| match fix {
                Fix::PickFlap { flaps } => Some(flaps),
                _ => None,
            })
            .unwrap_or_default(),
    }
}

/// The child's creases the move folded or turned: folded in the child, and
/// flat, absent or of the other letter in the parent.
pub(crate) fn explains(parent: &State, child: &State) -> Vec<SheetSegment> {
    let diff = parent.crease_diff(child);
    let made: Vec<EdgeId> = diff
        .added
        .iter()
        .chain(&diff.reversed)
        .copied()
        .chain(diff.refolded.iter().map(|r| r.edge))
        .collect();
    child
        .creases()
        .iter()
        .filter(|c| matches!(c.kind, CreaseKind::Folded(_)) && made.contains(&c.id))
        .map(|c| {
            let [a, b] = c.vertices.map(|v| child.vertices()[v.0 as usize]);
            SheetSegment::new(a, b)
        })
        .collect()
}

pub(crate) fn length([a, b]: [Point; 2]) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}
