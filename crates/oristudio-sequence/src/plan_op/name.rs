//! An engine request given sheet names in the state it applies to.

use oristudio_fold::{PetalHinge, ReverseAnalysis, Side, State, StoredOpening};
use oristudio_geometry::{Line, TOL};

use super::{
    EngineOp, Facing, Heading, OpRefusal, PetalLine, PlanOp, Point, SeenOpening, SeenPocket,
    Through, linear, seen_placement,
};

impl PlanOp {
    /// `op` on `state`, named by the sheet.
    pub fn name(state: &State, op: &EngineOp) -> Result<PlanOp, OpRefusal> {
        let at = Namer { state };
        let flipped = state.view().flipped;
        let facing = || Facing::of(state).ok_or(OpRefusal::Unnamed("facing point"));
        Ok(match op {
            EngineOp::Fold(op) => PlanOp::Fold {
                line: at.through(&op.line)?,
                toward: at.toward(&op.line, op.side)?,
                direction: op.direction,
                seed: op.seed.clone(),
                placement: seen_placement(&op.placement, flipped),
                closure: op.closure,
                facing: facing()?,
            },
            EngineOp::Precrease(op, extent) => PlanOp::Precrease {
                line: at.through(&op.line)?,
                toward: at.toward(&op.line, op.side)?,
                direction: op.direction,
                seed: op.seed.clone(),
                extent: *extent,
                facing: facing()?,
            },
            EngineOp::TurnOver => PlanOp::TurnOver,
            EngineOp::Rotate(angle) => PlanOp::Rotate { angle: *angle },
            EngineOp::Reverse(op, choices) => PlanOp::Reverse {
                line: at.through(&op.line)?,
                tip: at.toward(&op.line, op.side)?,
                anchor: op.anchor.clone(),
                kind: op.kind,
                openings: if choices.openings.is_empty() {
                    Vec::new()
                } else {
                    let analysis = state
                        .analyse_reverse(op)
                        .map_err(|r| OpRefusal::Refused(r.refusal.code()))?;
                    at.openings(&analysis, &choices.openings)?
                },
                order: choices.order.clone(),
                facing: facing()?,
            },
            EngineOp::Crimp(op, choices) => PlanOp::Crimp {
                first: at.through(&op.first)?,
                second: at.through(&op.second)?,
                tip: at.toward(&op.first, op.side)?,
                anchor: op.anchor.clone(),
                kind: op.kind,
                openings: if choices.openings.is_empty() {
                    Vec::new()
                } else {
                    let analysis = state
                        .analyse_crimp(op)
                        .map_err(|r| OpRefusal::Refused(r.refusal.code()))?;
                    at.openings(&analysis.tip, &choices.openings)?
                },
                order: choices.order.clone(),
                facing: facing()?,
            },
            EngineOp::Tuck(op, choices) => PlanOp::Tuck {
                line: at.through(&op.line)?,
                toward: at.toward(&op.line, op.side)?,
                direction: op.direction,
                seed: op.seed.clone(),
                target: op.target,
                additional_targets: op.additional_targets.clone(),
                order: choices.order.clone(),
                facing: facing()?,
            },
            EngineOp::Sink(op, choices) => PlanOp::Sink {
                line: at.through(&op.line)?,
                tip: at.toward(&op.line, op.side)?,
                anchor: op.anchor.clone(),
                kind: op.kind,
                pocket: choices.pocket.as_ref().map(|p| {
                    let (above, below) = if flipped {
                        (p.below, p.above)
                    } else {
                        (p.above, p.below)
                    };
                    SeenPocket { above, below }
                }),
                order: choices.order.clone(),
                facing: facing()?,
            },
            EngineOp::Squash(op, choices) => PlanOp::Squash {
                flap: op.flap,
                target: op.target.map(|d| at.heading(d)).transpose()?,
                direction: op.direction,
                hinge: op.hinge.map(|l| at.through(&l)).transpose()?,
                opening: op.opening,
                order: choices.completion.clone(),
                facing: facing()?,
            },
            EngineOp::Petal(op, choices) => PlanOp::Petal {
                hinge: match op.hinge {
                    PetalHinge::Crease { line } => PetalLine::Crease {
                        line: at.through(&line)?,
                    },
                    PetalHinge::Points { from, to } => PetalLine::Ends {
                        from: at.sheet_point(from)?,
                        to: at.sheet_point(to)?,
                    },
                },
                petal: op.petal,
                direction: op.direction,
                order: choices.completion.clone(),
                facing: facing()?,
            },
            EngineOp::RabbitEar(op, choices) => PlanOp::RabbitEar {
                corners: [
                    at.sheet_point(op.corners[0])?,
                    at.sheet_point(op.corners[1])?,
                    at.sheet_point(op.corners[2])?,
                ],
                emergent: at.heading(op.emergent)?,
                layers: op.layers.clone(),
                stayer: op.stayer,
                direction: op.direction,
                order: choices.completion.clone(),
                facing: facing()?,
            },
            EngineOp::Collapse {
                named,
                held_at,
                order,
            } => PlanOp::Collapse {
                named: named.clone(),
                held_at: *held_at,
                order: order.clone(),
            },
        })
    }
}

/// Model values given sheet names in one state.
struct Namer<'a> {
    state: &'a State,
}

impl Namer<'_> {
    /// The two sheet points farthest apart along the line among those whose
    /// images lie on it, for the most precise replay.
    fn through(&self, line: &Line) -> Result<Through, OpRefusal> {
        let mut lo: Option<(f64, Point)> = None;
        let mut hi: Option<(f64, Point)> = None;
        for face in self.state.faces() {
            let (Some(image), Some(t)) =
                (self.state.face_image(face.id), self.state.isometry(face.id))
            else {
                continue;
            };
            let Some((a, b)) = inside(line, image) else {
                continue;
            };
            let back = t.inverse();
            if lo.is_none_or(|(x, _)| a < x) {
                lo = Some((a, back.apply(line.point_at(a))));
            }
            if hi.is_none_or(|(x, _)| b > x) {
                hi = Some((b, back.apply(line.point_at(b))));
            }
        }
        match (lo, hi) {
            (Some((x, a)), Some((y, b))) if y - x > TOL => Ok(Through { a, b }),
            _ => Err(OpRefusal::Unnamed("line")),
        }
    }

    /// The paper's corner or crease vertex whose image lies farthest on
    /// `side`: the moving paper can be a sliver, and a face reaches farthest
    /// at a corner.
    fn toward(&self, line: &Line, side: Side) -> Result<Point, OpRefusal> {
        let sign = match side {
            Side::Positive => 1.0,
            Side::Negative => -1.0,
        };
        let vertices = self.state.vertices();
        self.state
            .faces()
            .iter()
            .filter_map(|f| {
                let t = self.state.isometry(f.id)?;
                Some(f.ring.iter().map(move |v| {
                    let p = vertices[v.0 as usize];
                    (sign * line.signed_distance(t.apply(p)), p)
                }))
            })
            .flatten()
            .filter(|(d, _)| *d > TOL)
            .max_by(|x, y| x.0.total_cmp(&y.0))
            .map(|(_, p)| p)
            .ok_or(OpRefusal::Unnamed("side"))
    }

    fn sheet_point(&self, p: Point) -> Result<Point, OpRefusal> {
        self.state
            .faces()
            .iter()
            .find_map(|f| {
                let image = self.state.face_image(f.id)?;
                contains(image, p)
                    .then(|| self.state.isometry(f.id).map(|t| t.inverse().apply(p)))?
            })
            .ok_or(OpRefusal::Unnamed("model point"))
    }

    fn heading(&self, d: [f64; 2]) -> Result<Heading, OpRefusal> {
        let root = self.state.root();
        let (Some(on), Some(t)) = (self.state.face_witness(root), self.state.isometry(root)) else {
            return Err(OpRefusal::Unnamed("heading"));
        };
        Ok(Heading {
            on,
            along: linear(&t.inverse(), d),
        })
    }

    fn openings(
        &self,
        analysis: &ReverseAnalysis,
        stored: &[StoredOpening],
    ) -> Result<Vec<SeenOpening>, OpRefusal> {
        let flipped = self.state.view().flipped;
        stored
            .iter()
            .map(|s| {
                let opening = analysis
                    .flaps
                    .iter()
                    .flat_map(|f| &f.openings)
                    .find(|o| &o.stored == s)
                    .ok_or(OpRefusal::Unnamed("opening"))?;
                let lower = opening
                    .lower
                    .iter()
                    .map(|&f| self.state.face_witness(f))
                    .collect::<Option<Vec<_>>>()
                    .ok_or(OpRefusal::Unnamed("opening"))?;
                let upper = s.upper.clone();
                Ok(if flipped {
                    SeenOpening {
                        above: lower,
                        below: upper,
                    }
                } else {
                    SeenOpening {
                        above: upper,
                        below: lower,
                    }
                })
            })
            .collect()
    }
}

/// The parameters along `line` of its part inside a convex counter-clockwise
/// polygon, if more than a point.
fn inside(line: &Line, polygon: &[Point]) -> Option<(f64, f64)> {
    let (foot, dir) = (line.point_at(0.0), line.direction());
    let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
    for (i, &a) in polygon.iter().enumerate() {
        let b = polygon[(i + 1) % polygon.len()];
        let e = [b[0] - a[0], b[1] - a[1]];
        let length = e[0].hypot(e[1]);
        if length == 0.0 {
            continue;
        }
        let c0 = (e[0] * (foot[1] - a[1]) - e[1] * (foot[0] - a[0])) / length;
        let c1 = (e[0] * dir[1] - e[1] * dir[0]) / length;
        if c1.abs() < 1e-12 {
            if c0 < -TOL {
                return None;
            }
            continue;
        }
        let t = -c0 / c1;
        if c1 > 0.0 {
            lo = lo.max(t);
        } else {
            hi = hi.min(t);
        }
    }
    (hi - lo > TOL).then_some((lo, hi))
}

fn contains(polygon: &[Point], p: Point) -> bool {
    polygon.iter().enumerate().all(|(i, &a)| {
        let b = polygon[(i + 1) % polygon.len()];
        let e = [b[0] - a[0], b[1] - a[1]];
        let length = e[0].hypot(e[1]);
        length == 0.0 || (e[0] * (p[1] - a[1]) - e[1] * (p[0] - a[0])) / length >= -TOL
    })
}
