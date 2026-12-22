//! Group 3 on the flat sheet: the closest construction to a line the planner
//! could not construct exactly.
//!
//! The inputs are the references a folder can find on the paper as it stands:
//! its edges and corners, the creases of exact steps made whole, and the
//! places those cross. Only these, so the error stated is the whole error: it
//! does not hide a crease that was itself made by eye. The search tries O1 to
//! O5 and O7 on them and keeps the fold nearest the target; among folds equally
//! near, the simpler construction.

use oristudio_geometry::construct::line_residual;
use oristudio_geometry::{Construction as Geometry, CornerName, Line, TOL};

use super::model::{ExactPart, Made, PlanBuilder, Point, error_percent_of};

/// How many creases and crossings the search takes, nearest the target first.
const MAX_CREASES: usize = 28;
const MAX_CROSSINGS: usize = 44;

/// The closest construction found.
#[derive(Debug, Clone)]
pub struct Judged {
    pub axiom: u8,
    pub root: u8,
    /// In the axiom's slot order.
    pub inputs: Vec<ExactPart>,
    /// How far it lands from the target, as a percentage of the paper's longer
    /// side.
    pub error_percent: f64,
}

#[derive(Clone)]
enum Source {
    Corner(CornerName),
    /// Indices into the pool's lines.
    Crossing(Vec<usize>),
}

struct Pool {
    lines: Vec<(ExactPart, Line)>,
    points: Vec<(Point, Source)>,
}

/// Simplest first: the folds a folder makes without sighting, then the rest.
fn rank(axiom: u8) -> u8 {
    match axiom {
        2 => 0,
        3 => 1,
        1 => 2,
        4 => 3,
        5 => 4,
        _ => 5,
    }
}

struct Best {
    error: f64,
    rank: u8,
    axiom: u8,
    root: u8,
    picks: Vec<Pick>,
}

#[derive(Clone, Copy)]
enum Pick {
    Point(usize),
    Line(usize),
}

impl Best {
    fn beats(&self, error: f64, rank: u8) -> bool {
        error < self.error - 1e-9 || ((error - self.error).abs() <= 1e-9 && rank < self.rank)
    }
}

/// The closest construction to `target` within `limit_percent`, or none.
pub fn closest(builder: &mut PlanBuilder, target: &Line, limit_percent: f64) -> Option<Judged> {
    let pool = pool(builder, target);
    let sheet = *builder.sheet();
    let mut best: Option<Best> = None;
    let mut offer = |axiom: u8, geometry: Geometry, picks: Vec<Pick>| {
        for root in geometry.lines(&sheet) {
            let error = error_percent_of(&sheet, target, &root.line);
            let rank = rank(axiom);
            if best.as_ref().is_none_or(|b| b.beats(error, rank)) {
                best = Some(Best {
                    error,
                    rank,
                    axiom,
                    root: root.root,
                    picks: picks.clone(),
                });
            }
        }
    };

    let points = &pool.points;
    let lines = &pool.lines;
    for (i, (p, _)) in points.iter().enumerate() {
        for (j, (q, _)) in points.iter().enumerate() {
            if i == j {
                continue;
            }
            if i < j {
                offer(
                    1,
                    Geometry::O1 { p: *p, q: *q },
                    vec![Pick::Point(i), Pick::Point(j)],
                );
            }
            offer(
                2,
                Geometry::O2 { p: *p, q: *q },
                vec![Pick::Point(i), Pick::Point(j)],
            );
        }
        for (k, (_, m)) in lines.iter().enumerate() {
            offer(
                4,
                Geometry::O4 { p: *p, m: *m },
                vec![Pick::Point(i), Pick::Line(k)],
            );
        }
    }
    for (a, (_, m1)) in lines.iter().enumerate() {
        for (b, (_, m2)) in lines.iter().enumerate() {
            if a != b {
                offer(
                    3,
                    Geometry::O3 { m1: *m1, m2: *m2 },
                    vec![Pick::Line(a), Pick::Line(b)],
                );
            }
        }
    }
    for (i, (pivot, _)) in points.iter().enumerate() {
        for (j, (p, _)) in points.iter().enumerate() {
            if i == j {
                continue;
            }
            for (k, (_, m1)) in lines.iter().enumerate() {
                offer(
                    5,
                    Geometry::O5 {
                        pivot: *pivot,
                        p: *p,
                        m1: *m1,
                    },
                    vec![Pick::Point(i), Pick::Point(j), Pick::Line(k)],
                );
            }
        }
    }
    for (i, (p, _)) in points.iter().enumerate() {
        for (a, (_, m1)) in lines.iter().enumerate() {
            for (b, (_, m2)) in lines.iter().enumerate() {
                if a != b {
                    offer(
                        7,
                        Geometry::O7 {
                            p: *p,
                            m1: *m1,
                            m2: *m2,
                        },
                        vec![Pick::Point(i), Pick::Line(a), Pick::Line(b)],
                    );
                }
            }
        }
    }

    let best = best.filter(|b| b.error <= limit_percent)?;
    let mut inputs = Vec::with_capacity(best.picks.len());
    for pick in &best.picks {
        inputs.push(match *pick {
            Pick::Line(k) => pool.lines[k].0.clone(),
            Pick::Point(i) => match &pool.points[i] {
                (_, Source::Corner(name)) => builder.corner(*name),
                (at, Source::Crossing(through)) => {
                    let parts: Vec<ExactPart> =
                        through.iter().map(|&k| pool.lines[k].0.clone()).collect();
                    builder.mark(*at, &parts).ok()?
                }
            },
        });
    }
    Some(Judged {
        axiom: best.axiom,
        root: best.root,
        inputs,
        error_percent: best.error,
    })
}

fn pool(builder: &PlanBuilder, target: &Line) -> Pool {
    let sheet = *builder.sheet();
    let mut lines: Vec<(ExactPart, Line)> = Vec::new();
    for side in oristudio_geometry::Sheet::EDGE_SIDES {
        let part = builder.edge(side);
        if let Some(line) = part.part().line() {
            lines.push((part, line));
        }
    }
    let mut creases: Vec<(ExactPart, Line)> = builder
        .steps()
        .iter()
        .filter(|s| s.how.is_exact() && s.made == Made::Whole)
        .filter_map(|s| {
            let part = builder.crease(builder.exact_ref(s.id)?).ok()?;
            Some((part, s.line))
        })
        .collect();
    creases.sort_by(|a, b| line_residual(&a.1, target).total_cmp(&line_residual(&b.1, target)));
    creases.truncate(MAX_CREASES);
    lines.extend(creases);

    let mut points: Vec<(Point, Source)> = Vec::new();
    for (name, at) in oristudio_geometry::Sheet::CORNER_NAMES
        .into_iter()
        .zip(sheet.corners())
    {
        points.push((at, Source::Corner(name)));
    }
    let mut crossings: Vec<(Point, Source)> = Vec::new();
    for (i, (_, a)) in lines.iter().enumerate() {
        for (_, (_, b)) in lines.iter().enumerate().skip(i + 1) {
            let Some(at) = a.intersect(b) else { continue };
            let known = |p: &(Point, Source)| {
                (p.0[0] - at[0]).abs() <= TOL && (p.0[1] - at[1]).abs() <= TOL
            };
            if !sheet.contains(at, TOL) || points.iter().any(known) || crossings.iter().any(known) {
                continue;
            }
            let through = lines
                .iter()
                .enumerate()
                .filter(|(_, (_, line))| line.distance_to_point(at) <= TOL)
                .map(|(k, _)| k)
                .collect();
            crossings.push((at, Source::Crossing(through)));
        }
    }
    crossings.sort_by(|a, b| {
        target
            .distance_to_point(a.0)
            .total_cmp(&target.distance_to_point(b.0))
    });
    crossings.truncate(MAX_CROSSINGS);
    points.extend(crossings);
    Pool { lines, points }
}
