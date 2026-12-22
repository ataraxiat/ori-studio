//! Groups 1 and 3 on a folded model: a reference for a fold line, from the
//! engine's landmarks and axioms.
//!
//! [`find_reference`] is group 1. Given a folded [`State`] and the line a move
//! must fold along, it looks for an exact construction from what the folder can
//! see on the model: two points on the line (O1), a point and its reflection
//! (O2), an edge or crease and its reflection (O3), a point and a line square to
//! it (O4), then the harder O5, O6 and O7. It searches backwards from the target
//! (which points reflect onto which lines) and then asks the engine, through
//! [`State::axiom_candidates`], whether the construction lands on it, so the
//! engine's own validity filters decide. Constructions whose inputs are all
//! visible come before those that reach under the top layer, and the simpler
//! axiom before the harder.
//!
//! [`judge_on_folded`] is group 3. With no exact construction it takes the
//! closest O1 to O4 construction from the references nearest the line, and
//! labels it with its error, or labels the step "By eye".
//!
//! A reference made from a crease that was itself folded by eye or approximately
//! is not exact, whatever the model says: the caller passes those creases as a
//! [`Taint`], and no construction here may use a feature on one.
//!
//! A target that is already a crease of the model needs no locating, and
//! [`find_reference`] returns none for it: the caller checks
//! [`oristudio_fold::Landmarks::line_of`] first.

use oristudio_fold::anchor::SheetSegment;
use oristudio_fold::landmarks::{Landmarks, SegmentKind};
use oristudio_fold::numerics::MIN_FEATURE;
use oristudio_fold::{Axiom, AxiomCandidate, Direction, PlainFold, Side, State};
use oristudio_geometry::construct::line_residual;
use oristudio_geometry::{Line, Paper, TOL};
use serde::Serialize;

use super::model::{Construction, CreasingPlan, How, Lettering, Part, Point, Segment};

/// The fold line to locate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FoldTarget {
    /// The line through two sheet points the fold makes a crease along.
    Sheet { a: Point, b: Point },
    /// A line in the state's model frame.
    Model(Line),
}

/// Creases made by eye or by an approximate construction, as sheet segments.
/// Nothing on one of them is an exact reference.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Taint {
    segments: Vec<Segment>,
}

impl Taint {
    pub fn new(segments: Vec<Segment>) -> Taint {
        Taint { segments }
    }

    /// Every crease of a flat plan that is not exact.
    pub fn of(plan: &CreasingPlan) -> Taint {
        Taint {
            segments: plan
                .steps()
                .iter()
                .filter(|s| !s.how.is_exact())
                .map(|s| s.segment)
                .collect(),
        }
    }

    pub fn add(&mut self, segment: Segment) {
        self.segments.push(segment);
    }

    fn touches_point(&self, p: Point) -> bool {
        self.segments
            .iter()
            .any(|s| distance_to_segment(p, *s) <= 1e-6)
    }

    fn lies_along(&self, segment: Segment) -> bool {
        let Some(line) = Line::from_points(segment[0], segment[1]) else {
            return false;
        };
        self.segments.iter().any(|s| {
            Line::from_points(s[0], s[1]).is_some_and(|other| other.approx_eq(&line)) && {
                let span = |p: Point| line.parameter(p);
                let (a0, a1) = ordered(span(segment[0]), span(segment[1]));
                let (b0, b1) = ordered(span(s[0]), span(s[1]));
                a1.min(b1) - a0.max(b0) > MIN_FEATURE
            }
        })
    }
}

fn ordered(a: f64, b: f64) -> (f64, f64) {
    if a <= b { (a, b) } else { (b, a) }
}

fn distance_to_segment(p: Point, segment: Segment) -> f64 {
    let [a, b] = segment;
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length2 = dx * dx + dy * dy;
    let t = if length2 <= 0.0 {
        0.0
    } else {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length2).clamp(0.0, 1.0)
    };
    (p[0] - (a[0] + t * dx)).hypot(p[1] - (a[1] + t * dy))
}

/// A located fold line: how it is found, and what the move needs to make it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Located {
    pub how: How,
    /// The line to fold along, in the state's model frame: the construction's
    /// line, or for a fold by eye the target.
    pub fold_line: Line,
    /// The side of `fold_line` that moves, when the construction implies one.
    pub side: Option<Side>,
    /// The flaps that move and are on top as the paper lies, when the side is
    /// known and the engine can say.
    pub flaps: Vec<Part>,
}

/// Group 1: an exact construction for the fold, or none.
pub fn find_reference(
    state: &State,
    target: &FoldTarget,
    taint: &Taint,
    lettering: &mut Lettering,
) -> Option<Located> {
    let line = target_line(state, target)?;
    let view = View::of(state, taint);
    let found = view.exact(state, &line)?;
    view.locate(state, found, How::exact, lettering)
}

/// Group 3 on the folded model: the closest construction within
/// `limit_percent` of the paper's side, or a fold by eye. None only when the
/// target is not a line on the paper.
pub fn judge_on_folded(
    state: &State,
    target: &FoldTarget,
    taint: &Taint,
    limit_percent: f64,
    lettering: &mut Lettering,
) -> Option<Located> {
    let line = target_line(state, target)?;
    let view = View::of(state, taint);
    chord(state, &line)?;
    match view.closest(state, &line, limit_percent) {
        Some((found, error_percent)) => view.locate(
            state,
            found,
            |construction| How::Approximate {
                construction,
                error_percent,
            },
            lettering,
        ),
        None => Some(Located {
            how: How::ByEye,
            fold_line: line,
            side: None,
            flaps: Vec::new(),
        }),
    }
}

/// Groups 1 then 3: the exact reference if there is one, else the judgement.
pub fn locate(
    state: &State,
    target: &FoldTarget,
    taint: &Taint,
    limit_percent: f64,
    lettering: &mut Lettering,
) -> Option<Located> {
    find_reference(state, target, taint, lettering)
        .or_else(|| judge_on_folded(state, target, taint, limit_percent, lettering))
}

fn target_line(state: &State, target: &FoldTarget) -> Option<Line> {
    match target {
        FoldTarget::Model(line) => Some(*line),
        FoldTarget::Sheet { a, b } => {
            Line::from_points(state.resolve_point(*a)?, state.resolve_point(*b)?)
        }
    }
}

/// The two ends of the line's run on the paper, outermost first and last.
fn chord(state: &State, line: &Line) -> Option<[Point; 2]> {
    let silhouette = state.silhouette();
    let mut ends: Option<(f64, f64)> = None;
    for (t0, t1) in silhouette.intervals(line) {
        ends = Some(match ends {
            None => (t0, t1),
            Some((a, b)) => (a.min(t0), b.max(t1)),
        });
    }
    let (t0, t1) = ends?;
    (t1 - t0 > TOL).then(|| [line.point_at(t0), line.point_at(t1)])
}

/// The gap between two lines over the paper, as a percentage of its longer
/// side, which the unit frame makes 1.
fn error_percent(state: &State, target: &Line, made: &Line) -> f64 {
    let mut worst: f64 = 0.0;
    for (line, other) in [(target, made), (made, target)] {
        if let Some(ends) = chord(state, line) {
            for end in ends {
                worst = worst.max(other.distance_to_point(end));
            }
        }
    }
    worst * 100.0
}

#[derive(Clone, Copy, PartialEq)]
enum Input {
    Point(usize),
    Segment(usize),
}

struct PointInfo {
    at: Point,
    /// The sheet point that names it: an exact source, visible if one is.
    sheet: Point,
    visible: bool,
}

struct SegmentInfo {
    sheet: SheetSegment,
    kind: SegmentKind,
    /// The line landmark it lies on.
    line: usize,
    visible: bool,
}

struct Found {
    axiom: Axiom,
    candidate: AxiomCandidate,
    inputs: Vec<Input>,
    hidden: usize,
    rank: u8,
}

/// The landmarks of a state that are exact to use, by index.
struct View {
    landmarks: Landmarks,
    points: Vec<Option<PointInfo>>,
    segments: Vec<Option<SegmentInfo>>,
}

/// Simplest first: the folds made without sighting, then the rest.
fn rank(axiom: &Axiom) -> u8 {
    match axiom.number() {
        2 => 0,
        3 => 1,
        1 => 2,
        4 => 3,
        5 => 4,
        7 => 5,
        _ => 6,
    }
}

impl View {
    fn of(state: &State, taint: &Taint) -> View {
        let landmarks = state.landmarks(&[]);
        let points = landmarks
            .points
            .iter()
            .map(|p| {
                if p.sources.iter().any(|s| taint.touches_point(s.sheet)) {
                    return None;
                }
                let source = p.sources.iter().find(|s| s.visible).or(p.sources.first())?;
                Some(PointInfo {
                    at: p.at,
                    sheet: source.sheet,
                    visible: p.visible,
                })
            })
            .collect();
        let segments = landmarks
            .segments
            .iter()
            .map(|s| {
                if taint.lies_along([s.sheet.a, s.sheet.b]) {
                    return None;
                }
                Some(SegmentInfo {
                    sheet: s.sheet,
                    kind: s.kind,
                    line: s.line,
                    visible: !s.visible.is_empty(),
                })
            })
            .collect();
        View {
            landmarks,
            points,
            segments,
        }
    }

    fn point(&self, i: usize) -> Option<&PointInfo> {
        self.points.get(i)?.as_ref()
    }

    fn line_of(&self, line: usize) -> Option<&Line> {
        self.landmarks.lines.get(line).map(|l| &l.line)
    }

    /// The segments on a line landmark, visible ones first, at most `limit`.
    fn segments_on(&self, line: usize, limit: usize) -> Vec<usize> {
        let mut on: Vec<usize> = self
            .segments
            .iter()
            .enumerate()
            .filter(|(_, s)| s.as_ref().is_some_and(|s| s.line == line))
            .map(|(i, _)| i)
            .collect();
        on.sort_by_key(|&i| (!self.segments[i].as_ref().is_some_and(|s| s.visible), i));
        on.truncate(limit);
        on
    }

    fn input_visible(&self, input: Input) -> bool {
        match input {
            Input::Point(i) => self.point(i).is_some_and(|p| p.visible),
            Input::Segment(i) => self
                .segments
                .get(i)
                .and_then(Option::as_ref)
                .is_some_and(|s| s.visible),
        }
    }

    fn axiom(&self, number: u8, inputs: &[Input]) -> Option<Axiom> {
        let p = |i: usize| match inputs.get(i)? {
            Input::Point(k) => Some(self.point(*k)?.sheet),
            Input::Segment(_) => None,
        };
        let m = |i: usize| match inputs.get(i)? {
            Input::Segment(k) => Some(self.segments.get(*k)?.as_ref()?.sheet),
            Input::Point(_) => None,
        };
        Some(match number {
            1 => Axiom::O1 { p: p(0)?, q: p(1)? },
            2 => Axiom::O2 { p: p(0)?, q: p(1)? },
            3 => Axiom::O3 {
                m1: m(0)?,
                m2: m(1)?,
            },
            4 => Axiom::O4 { p: p(0)?, m: m(1)? },
            5 => Axiom::O5 {
                pivot: p(0)?,
                p: p(1)?,
                m1: m(2)?,
            },
            6 => Axiom::O6 {
                p1: p(0)?,
                m1: m(1)?,
                p2: p(2)?,
                m2: m(3)?,
            },
            7 => Axiom::O7 {
                p: p(0)?,
                m1: m(1)?,
                m2: m(2)?,
            },
            _ => return None,
        })
    }

    /// The engine's candidate for `number` on `inputs` that lands on `line`.
    fn lands(&self, state: &State, number: u8, inputs: Vec<Input>, line: &Line) -> Option<Found> {
        let axiom = self.axiom(number, &inputs)?;
        let candidate = state
            .axiom_candidates(&axiom)
            .ok()?
            .into_iter()
            .find(|c| c.line.approx_eq(line))?;
        Some(Found {
            hidden: inputs.iter().filter(|i| !self.input_visible(**i)).count(),
            rank: rank(&axiom),
            axiom,
            candidate,
            inputs,
        })
    }

    /// The best exact construction for `line`, simple tier first.
    fn exact(&self, state: &State, line: &Line) -> Option<Found> {
        if self.landmarks.line_of(line).is_some() {
            return None;
        }
        let on_line: Vec<usize> = (0..self.points.len())
            .filter(|&i| {
                self.point(i)
                    .is_some_and(|p| line.distance_to_point(p.at) <= TOL)
            })
            .collect();
        let square: Vec<usize> = (0..self.landmarks.lines.len())
            .filter(|&l| {
                self.line_of(l)
                    .is_some_and(|m| m.dot(line).abs() <= TOL && !m.approx_eq(line))
            })
            .collect();

        let mut simple = Vec::new();
        for (a, &i) in on_line.iter().enumerate() {
            for &j in &on_line[a + 1..] {
                if let (Some(p), Some(q)) = (self.point(i), self.point(j))
                    && (p.at[0] - q.at[0]).hypot(p.at[1] - q.at[1]) > MIN_FEATURE
                {
                    simple.extend(self.lands(
                        state,
                        1,
                        vec![Input::Point(i), Input::Point(j)],
                        line,
                    ));
                }
            }
            for &l in &square {
                for k in self.segments_on(l, 2) {
                    simple.extend(self.lands(
                        state,
                        4,
                        vec![Input::Point(i), Input::Segment(k)],
                        line,
                    ));
                }
            }
        }
        let reflected = self.reflections(line);
        for &(i, j) in &reflected.points {
            if i < j {
                simple.extend(self.lands(state, 2, vec![Input::Point(i), Input::Point(j)], line));
            }
        }
        for &(a, b) in &reflected.lines {
            if a < b {
                for ka in self.segments_on(a, 3) {
                    for kb in self.segments_on(b, 3) {
                        simple.extend(self.lands(
                            state,
                            3,
                            vec![Input::Segment(ka), Input::Segment(kb)],
                            line,
                        ));
                    }
                }
            }
        }
        if let Some(best) = best_of(simple) {
            return Some(best);
        }

        let mut hard = Vec::new();
        for &(p, l) in &reflected.point_on_line {
            for k in self.segments_on(l, 2) {
                for &pivot in &on_line {
                    hard.extend(self.lands(
                        state,
                        5,
                        vec![Input::Point(pivot), Input::Point(p), Input::Segment(k)],
                        line,
                    ));
                }
                for &sq in &square {
                    for k2 in self.segments_on(sq, 2) {
                        hard.extend(self.lands(
                            state,
                            7,
                            vec![Input::Point(p), Input::Segment(k), Input::Segment(k2)],
                            line,
                        ));
                    }
                }
            }
        }
        for (a, &(p1, l1)) in reflected.point_on_line.iter().enumerate() {
            for &(p2, l2) in &reflected.point_on_line[a + 1..] {
                if p1 == p2 {
                    continue;
                }
                for k1 in self.segments_on(l1, 2) {
                    for k2 in self.segments_on(l2, 2) {
                        hard.extend(self.lands(
                            state,
                            6,
                            vec![
                                Input::Point(p1),
                                Input::Segment(k1),
                                Input::Point(p2),
                                Input::Segment(k2),
                            ],
                            line,
                        ));
                    }
                }
            }
        }
        best_of(hard)
    }

    /// What the target's reflection takes onto what: pairs of points, pairs of
    /// lines, and each point whose image lies on a line.
    fn reflections(&self, line: &Line) -> Reflections {
        let mut out = Reflections::default();
        for i in 0..self.points.len() {
            let Some(p) = self.point(i) else { continue };
            if line.distance_to_point(p.at) <= MIN_FEATURE {
                continue;
            }
            let image = line.reflect_point(p.at);
            for j in 0..self.points.len() {
                if j != i
                    && self.point(j).is_some_and(|q| {
                        (q.at[0] - image[0]).abs() <= TOL && (q.at[1] - image[1]).abs() <= TOL
                    })
                {
                    out.points.push((i, j));
                }
            }
            for (l, landmark) in self.landmarks.lines.iter().enumerate() {
                if landmark.line.distance_to_point(image) <= TOL
                    && landmark.line.distance_to_point(p.at) > MIN_FEATURE
                    && !landmark.line.approx_eq(line)
                {
                    out.point_on_line.push((i, l));
                }
            }
        }
        for (a, one) in self.landmarks.lines.iter().enumerate() {
            if one.line.approx_eq(line) {
                continue;
            }
            let Some(image) = line.reflect_line(&one.line) else {
                continue;
            };
            for (b, two) in self.landmarks.lines.iter().enumerate() {
                if a != b && two.line.approx_eq(&image) {
                    out.lines.push((a, b));
                }
            }
        }
        out
    }

    /// The closest O1 to O4 construction from the references nearest `line`.
    fn closest(&self, state: &State, line: &Line, limit_percent: f64) -> Option<(Found, f64)> {
        let mut points: Vec<usize> = (0..self.points.len())
            .filter(|&i| self.point(i).is_some())
            .collect();
        points.sort_by(|&a, &b| {
            let near = |i: usize| {
                self.point(i)
                    .map_or(f64::MAX, |p| line.distance_to_point(p.at))
            };
            near(a).total_cmp(&near(b))
        });
        points.truncate(14);
        let mut lines: Vec<usize> = (0..self.landmarks.lines.len())
            .filter(|&l| {
                self.line_of(l).is_some_and(|m| !m.approx_eq(line))
                    && !self.segments_on(l, 1).is_empty()
            })
            .collect();
        lines.sort_by(|&a, &b| {
            let near = |l: usize| self.line_of(l).map_or(f64::MAX, |m| line_residual(m, line));
            near(a).total_cmp(&near(b))
        });
        lines.truncate(10);
        let segments: Vec<usize> = lines
            .iter()
            .filter_map(|&l| self.segments_on(l, 1).first().copied())
            .collect();

        let mut tries: Vec<(u8, Vec<Input>)> = Vec::new();
        for (a, &i) in points.iter().enumerate() {
            for &j in &points[a + 1..] {
                tries.push((1, vec![Input::Point(i), Input::Point(j)]));
                tries.push((2, vec![Input::Point(i), Input::Point(j)]));
            }
            for &k in &segments {
                tries.push((4, vec![Input::Point(i), Input::Segment(k)]));
            }
        }
        for (a, &k) in segments.iter().enumerate() {
            for &m in &segments[a + 1..] {
                tries.push((3, vec![Input::Segment(k), Input::Segment(m)]));
            }
        }

        let mut best: Option<(Found, f64)> = None;
        for (number, inputs) in tries {
            let Some(axiom) = self.axiom(number, &inputs) else {
                continue;
            };
            let Ok(candidates) = state.axiom_candidates(&axiom) else {
                continue;
            };
            for candidate in candidates {
                let error = error_percent(state, line, &candidate.line);
                let found = Found {
                    hidden: inputs.iter().filter(|i| !self.input_visible(**i)).count(),
                    rank: rank(&axiom),
                    axiom: axiom.clone(),
                    candidate,
                    inputs: inputs.clone(),
                };
                let better = best.as_ref().is_none_or(|(held, held_error)| {
                    error < held_error - 1e-9
                        || ((error - held_error).abs() <= 1e-9
                            && (found.hidden, found.rank) < (held.hidden, held.rank))
                });
                if better {
                    best = Some((found, error));
                }
            }
        }
        best.filter(|(_, error)| *error <= limit_percent)
    }

    /// The parts a sentence names, the flaps the fold moves, and the label.
    fn locate(
        &self,
        state: &State,
        found: Found,
        how: impl FnOnce(Construction) -> How,
        lettering: &mut Lettering,
    ) -> Option<Located> {
        let parts: Vec<Part> = found
            .inputs
            .iter()
            .filter_map(|input| match *input {
                Input::Point(i) => self.point(i).map(|p| Part::Point {
                    letter: lettering.letter_for(p.sheet),
                    at: p.sheet,
                }),
                Input::Segment(i) => {
                    let s = self.segments.get(i)?.as_ref()?;
                    let segment = [s.sheet.a, s.sheet.b];
                    Some(match s.kind {
                        SegmentKind::RawEdge => Part::Edge {
                            side: None,
                            segment,
                        },
                        SegmentKind::Bend | SegmentKind::Crease => Part::Crease {
                            made_by: None,
                            segment,
                        },
                    })
                }
            })
            .collect();
        let fold_line = found.candidate.line;
        let side = found.candidate.side;
        let flaps = side
            .map(|side| visible_flaps(state, fold_line, side))
            .unwrap_or_default();
        let construction =
            Construction::new(found.axiom.number(), parts, found.candidate.root).ok()?;
        Some(Located {
            how: how(construction),
            fold_line,
            side,
            flaps,
        })
    }
}

impl How {
    fn exact(construction: Construction) -> How {
        How::Exact { construction }
    }
}

#[derive(Default)]
struct Reflections {
    /// `(p, q)`: the target reflects `p` onto `q`.
    points: Vec<(usize, usize)>,
    /// `(a, b)`: the target reflects line `a` onto line `b`.
    lines: Vec<(usize, usize)>,
    /// `(p, l)`: the target reflects `p` onto line `l`.
    point_on_line: Vec<(usize, usize)>,
}

fn best_of(found: Vec<Found>) -> Option<Found> {
    found.into_iter().min_by_key(|f| (f.hidden, f.rank))
}

/// The flaps on the moving side that the viewer sees on top at one of their
/// points.
fn visible_flaps(state: &State, line: Line, side: Side) -> Vec<Part> {
    let Ok(analysis) = state.analyse_fold(&PlainFold::new(line, side, Direction::Valley)) else {
        return Vec::new();
    };
    analysis
        .flaps
        .iter()
        .filter_map(|flap| {
            let image = state.resolve_point(flap.witness)?;
            let (face, _) = state.top_visible_at(image)?;
            flap.faces
                .contains(&face)
                .then_some(Part::Flap { at: flap.witness })
        })
        .collect()
}
