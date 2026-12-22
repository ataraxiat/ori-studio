//! A plan operation on the paper moved by a [`Variant`].

use oristudio_fold::{
    CollapseCrease, CollapseNamed, CollapseNewCrease, CollapseNewMark, CollapseTo, Extent, Letter,
    Placement, Seed, WitnessOrder,
};

use super::{Facing, Heading, PetalLine, PlanOp, Point, SeenOpening, SeenPocket, Through};
use crate::symmetry::Variant;

impl PlanOp {
    /// The same step on the paper moved by `v`: every sheet point mapped,
    /// and with the sides exchanged, the viewer's side, the stored orders'
    /// signs and a collapse's letters all turned.
    pub fn transformed(&self, v: Variant) -> PlanOp {
        let p = |x: Point| v.point(x);
        let through = |t: &Through| Through {
            a: p(t.a),
            b: p(t.b),
        };
        let heading = |h: &Heading| Heading {
            on: p(h.on),
            along: v.symmetry.vector(h.along),
        };
        let seed = |s: &Seed| match s {
            Seed::All => Seed::All,
            Seed::Depth { at, layers } => Seed::Depth {
                at: p(*at),
                layers: *layers,
            },
            Seed::Flaps { at } => Seed::Flaps {
                at: at.iter().map(|&x| p(x)).collect(),
            },
        };
        let order = |o: &Option<WitnessOrder>| o.as_ref().map(|o| witnesses(o, v));
        let points = |xs: &[Point]| xs.iter().map(|&x| p(x)).collect::<Vec<_>>();
        let openings = |os: &[SeenOpening]| {
            os.iter()
                .map(|o| SeenOpening {
                    above: points(&o.above),
                    below: points(&o.below),
                })
                .collect::<Vec<_>>()
        };
        match self {
            PlanOp::Fold {
                line,
                toward,
                direction,
                seed: s,
                placement,
                closure,
                facing,
            } => PlanOp::Fold {
                line: through(line),
                toward: p(*toward),
                direction: *direction,
                seed: seed(s),
                placement: match placement {
                    Placement::OnTop => Placement::OnTop,
                    Placement::Over { at } => Placement::Over { at: p(*at) },
                    Placement::Under { at } => Placement::Under { at: p(*at) },
                },
                closure: *closure,
                facing: facing.transformed(v),
            },
            PlanOp::Precrease {
                line,
                toward,
                direction,
                seed: s,
                extent,
                facing,
            } => PlanOp::Precrease {
                line: through(line),
                toward: p(*toward),
                direction: *direction,
                seed: seed(s),
                extent: match *extent {
                    Extent::Whole => Extent::Whole,
                    Extent::Segment { from, to } => Extent::Segment {
                        from: p(from),
                        to: p(to),
                    },
                    Extent::Pinch { at, length } => Extent::Pinch { at: p(at), length },
                },
                facing: facing.transformed(v),
            },
            PlanOp::TurnOver => PlanOp::TurnOver,
            PlanOp::Rotate { angle } => PlanOp::Rotate {
                angle: if v.symmetry.mirrored { -angle } else { *angle },
            },
            PlanOp::Reverse {
                line,
                tip,
                anchor,
                kind,
                openings: o,
                order: w,
                facing,
            } => PlanOp::Reverse {
                line: through(line),
                tip: p(*tip),
                anchor: seed(anchor),
                kind: *kind,
                openings: openings(o),
                order: order(w),
                facing: facing.transformed(v),
            },
            PlanOp::Crimp {
                first,
                second,
                tip,
                anchor,
                kind,
                openings: o,
                order: w,
                facing,
            } => PlanOp::Crimp {
                first: through(first),
                second: through(second),
                tip: p(*tip),
                anchor: seed(anchor),
                kind: *kind,
                openings: openings(o),
                order: order(w),
                facing: facing.transformed(v),
            },
            PlanOp::Tuck {
                line,
                toward,
                direction,
                seed: s,
                target,
                additional_targets,
                order: w,
                facing,
            } => PlanOp::Tuck {
                line: through(line),
                toward: p(*toward),
                direction: *direction,
                seed: seed(s),
                target: p(*target),
                additional_targets: points(additional_targets),
                order: order(w),
                facing: facing.transformed(v),
            },
            PlanOp::Sink {
                line,
                tip,
                anchor,
                kind,
                pocket,
                order: w,
                facing,
            } => PlanOp::Sink {
                line: through(line),
                tip: p(*tip),
                anchor: seed(anchor),
                kind: *kind,
                pocket: pocket.map(|k| SeenPocket {
                    above: p(k.above),
                    below: p(k.below),
                }),
                order: order(w),
                facing: facing.transformed(v),
            },
            PlanOp::Squash {
                flap,
                target,
                direction,
                hinge,
                opening,
                order: w,
                facing,
            } => PlanOp::Squash {
                flap: p(*flap),
                target: target.as_ref().map(heading),
                direction: *direction,
                hinge: hinge.as_ref().map(through),
                opening: *opening,
                order: order(w),
                facing: facing.transformed(v),
            },
            PlanOp::Petal {
                hinge,
                petal,
                direction,
                order: w,
                facing,
            } => PlanOp::Petal {
                hinge: match hinge {
                    PetalLine::Crease { line } => PetalLine::Crease {
                        line: through(line),
                    },
                    PetalLine::Ends { from, to } => PetalLine::Ends {
                        from: p(*from),
                        to: p(*to),
                    },
                },
                petal: p(*petal),
                direction: *direction,
                order: order(w),
                facing: facing.transformed(v),
            },
            PlanOp::RabbitEar {
                corners,
                emergent,
                layers,
                stayer,
                direction,
                order: w,
                facing,
            } => PlanOp::RabbitEar {
                corners: corners.map(p),
                emergent: heading(emergent),
                layers: seed(layers),
                stayer: p(*stayer),
                direction: *direction,
                order: order(w),
                facing: facing.transformed(v),
            },
            PlanOp::Collapse {
                named,
                held_at,
                order: w,
            } => PlanOp::Collapse {
                named: collapse_named(named, v),
                held_at: held_at.map(p),
                order: witnesses(w, v),
            },
        }
    }
}

impl Facing {
    fn transformed(&self, v: Variant) -> Facing {
        Facing {
            at: v.point(self.at),
            front: self.front != v.swapped,
        }
    }
}

fn witnesses(order: &WitnessOrder, v: Variant) -> WitnessOrder {
    WitnessOrder {
        faces: order.faces.iter().map(|&x| v.point(x)).collect(),
        orders: order
            .orders
            .iter()
            .map(|&(f, g, s)| (f, g, if v.swapped { -s } else { s }))
            .collect(),
    }
}

fn collapse_named(named: &CollapseNamed, v: Variant) -> CollapseNamed {
    let letter = |l: Letter| match (l, v.swapped) {
        (Letter::Mountain, true) => Letter::Valley,
        (Letter::Valley, true) => Letter::Mountain,
        (l, false) => l,
    };
    CollapseNamed {
        creases: named
            .creases
            .iter()
            .map(|c| CollapseCrease {
                a: v.point(c.a),
                b: v.point(c.b),
                to: match (c.to, v.swapped) {
                    (CollapseTo::Mountain, true) => CollapseTo::Valley,
                    (CollapseTo::Valley, true) => CollapseTo::Mountain,
                    (to, _) => to,
                },
                angle: c.angle,
            })
            .collect(),
        new_creases: named
            .new_creases
            .iter()
            .map(|c| CollapseNewCrease {
                a: v.point(c.a),
                b: v.point(c.b),
                to: letter(c.to),
                angle: c.angle,
            })
            .collect(),
        new_marks: named
            .new_marks
            .iter()
            .map(|m| CollapseNewMark {
                a: v.point(m.a),
                b: v.point(m.b),
                letter: letter(m.letter),
            })
            .collect(),
    }
}
