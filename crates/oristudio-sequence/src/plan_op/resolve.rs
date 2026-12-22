//! A plan operation read in one state: its sheet names resolved into the
//! engine's request, and the request applied.

use oristudio_fold::{
    CollapseError, CollapseLanded, CompletionLimits, CompoundRefused, CrimpFold, CrimpOutcome,
    PetalFold, PetalHinge, PlainFold, RabbitEar, ReverseChoices, ReverseFold, ReverseOutcome, Side,
    SinkChoices, SinkFold, SinkOutcome, Squash, State, StoredOpening, StoredPocket, TuckChoices,
    TuckFold, TuckOutcome, VertexChoices, VertexOutcome, collapse,
};
use oristudio_geometry::Line;

use super::{
    EngineOp, Heading, OpRefusal, PetalLine, PlanOp, Point, SeenOpening, Through, linear,
    seen_placement,
};

impl PlanOp {
    /// The step in this state's frame, or why it names nothing here.
    pub fn resolve(&self, state: &State) -> Result<EngineOp, OpRefusal> {
        if let Some(facing) = self.facing() {
            facing.check(state)?;
        }
        let at = Resolver { state };
        let flipped = state.view().flipped;
        Ok(match self {
            PlanOp::Fold {
                line,
                toward,
                direction,
                seed,
                placement,
                closure,
                ..
            } => {
                let (line, side) = at.line_and_side(line, *toward)?;
                EngineOp::Fold(PlainFold {
                    line,
                    side,
                    direction: *direction,
                    seed: seed.clone(),
                    placement: seen_placement(placement, flipped),
                    closure: *closure,
                })
            }
            PlanOp::Precrease {
                line,
                toward,
                direction,
                seed,
                extent,
                ..
            } => {
                let (line, side) = at.line_and_side(line, *toward)?;
                EngineOp::Precrease(
                    PlainFold::new(line, side, *direction).with_seed(seed.clone()),
                    *extent,
                )
            }
            PlanOp::TurnOver => EngineOp::TurnOver,
            PlanOp::Rotate { angle } => EngineOp::Rotate(*angle),
            PlanOp::Reverse {
                line,
                tip,
                anchor,
                kind,
                openings,
                order,
                ..
            } => {
                let (line, side) = at.line_and_side(line, *tip)?;
                EngineOp::Reverse(
                    ReverseFold {
                        line,
                        side,
                        anchor: anchor.clone(),
                        kind: *kind,
                    },
                    ReverseChoices {
                        openings: stored_openings(openings, flipped),
                        order: order.clone(),
                    },
                )
            }
            PlanOp::Crimp {
                first,
                second,
                tip,
                anchor,
                kind,
                openings,
                order,
                ..
            } => {
                let (first, side) = at.line_and_side(first, *tip)?;
                EngineOp::Crimp(
                    CrimpFold {
                        first,
                        second: at.line(second)?,
                        side,
                        anchor: anchor.clone(),
                        kind: *kind,
                    },
                    ReverseChoices {
                        openings: stored_openings(openings, flipped),
                        order: order.clone(),
                    },
                )
            }
            PlanOp::Tuck {
                line,
                toward,
                direction,
                seed,
                target,
                additional_targets,
                order,
                ..
            } => {
                let (line, side) = at.line_and_side(line, *toward)?;
                EngineOp::Tuck(
                    TuckFold {
                        line,
                        side,
                        direction: *direction,
                        seed: seed.clone(),
                        target: *target,
                        additional_targets: additional_targets.clone(),
                    },
                    TuckChoices {
                        order: order.clone(),
                    },
                )
            }
            PlanOp::Sink {
                line,
                tip,
                anchor,
                kind,
                pocket,
                order,
                ..
            } => {
                let (line, side) = at.line_and_side(line, *tip)?;
                EngineOp::Sink(
                    SinkFold {
                        line,
                        side,
                        anchor: anchor.clone(),
                        kind: *kind,
                    },
                    SinkChoices {
                        pocket: pocket.map(|p| {
                            let (above, below) = if flipped {
                                (p.below, p.above)
                            } else {
                                (p.above, p.below)
                            };
                            StoredPocket { above, below }
                        }),
                        order: order.clone(),
                    },
                )
            }
            PlanOp::Squash {
                flap,
                target,
                direction,
                hinge,
                opening,
                order,
                ..
            } => EngineOp::Squash(
                Squash {
                    flap: *flap,
                    target: target.map(|h| at.heading(&h)).transpose()?,
                    direction: *direction,
                    hinge: hinge.map(|h| at.line(&h)).transpose()?,
                    opening: *opening,
                },
                VertexChoices {
                    completion: order.clone(),
                },
            ),
            PlanOp::Petal {
                hinge,
                petal,
                direction,
                order,
                ..
            } => EngineOp::Petal(
                PetalFold {
                    hinge: match hinge {
                        PetalLine::Crease { line } => PetalHinge::Crease {
                            line: at.line(line)?,
                        },
                        PetalLine::Ends { from, to } => PetalHinge::Points {
                            from: at.image(*from)?,
                            to: at.image(*to)?,
                        },
                    },
                    petal: *petal,
                    direction: *direction,
                },
                VertexChoices {
                    completion: order.clone(),
                },
            ),
            PlanOp::RabbitEar {
                corners,
                emergent,
                layers,
                stayer,
                direction,
                order,
                ..
            } => EngineOp::RabbitEar(
                RabbitEar {
                    corners: [
                        at.image(corners[0])?,
                        at.image(corners[1])?,
                        at.image(corners[2])?,
                    ],
                    emergent: at.heading(emergent)?,
                    layers: layers.clone(),
                    stayer: *stayer,
                    direction: *direction,
                },
                VertexChoices {
                    completion: order.clone(),
                },
            ),
            PlanOp::Collapse {
                named,
                held_at,
                order,
            } => EngineOp::Collapse {
                named: named.clone(),
                held_at: *held_at,
                order: order.clone(),
            },
        })
    }
}

impl EngineOp {
    /// The state the engine lands, when its stored choices decide one.
    pub fn apply(&self, state: &State) -> Result<State, OpRefusal> {
        let refused = |r: oristudio_fold::Refused| OpRefusal::Refused(r.refusal.code());
        match self {
            EngineOp::Fold(op) => state.fold(op).map(|f| f.state).map_err(refused),
            EngineOp::Precrease(op, extent) => state
                .precrease_extent(op, extent)
                .map(|f| f.state)
                .map_err(refused),
            EngineOp::TurnOver => Ok(state.turn_over()),
            EngineOp::Rotate(angle) => Ok(state.rotate(*angle)),
            EngineOp::Reverse(op, c) => match state.reverse_fold(op, c).map_err(compound)? {
                ReverseOutcome::Landed(f) => Ok(f.state),
                ReverseOutcome::ChooseOrder(_) | ReverseOutcome::ChooseOpening(_) => {
                    Err(OpRefusal::Undecided)
                }
            },
            EngineOp::Crimp(op, c) => match state.crimp_fold(op, c).map_err(compound)? {
                CrimpOutcome::Landed(f) => Ok(f.state),
                CrimpOutcome::ChooseOrder(_) | CrimpOutcome::ChooseOpening(_) => {
                    Err(OpRefusal::Undecided)
                }
            },
            EngineOp::Tuck(op, c) => match state.tuck_fold(op, c).map_err(compound)? {
                TuckOutcome::Landed(f) => Ok(f.state),
                TuckOutcome::ChooseOrder(_) => Err(OpRefusal::Undecided),
            },
            EngineOp::Sink(op, c) => match state.sink(op, c).map_err(compound)? {
                SinkOutcome::Landed(f) => Ok(f.state),
                SinkOutcome::ChooseOrder(_) | SinkOutcome::ChoosePocket(_) => {
                    Err(OpRefusal::Undecided)
                }
            },
            EngineOp::Squash(op, c) => vertex(state.squash(op, c)),
            EngineOp::Petal(op, c) => vertex(state.petal_fold(op, c)),
            EngineOp::RabbitEar(op, c) => vertex(state.rabbit_ear(op, c)),
            EngineOp::Collapse {
                named,
                held_at,
                order,
            } => {
                let landed = collapse(state, named, *held_at, order, &CompletionLimits::default())
                    .map_err(|e| match e {
                        CollapseError::Refused(r) => OpRefusal::Refused(r.code()),
                        CollapseError::Import(r) => OpRefusal::Refused(r.code()),
                    })?
                    .map_err(|_| OpRefusal::Broken)?;
                #[allow(unreachable_patterns)]
                match landed {
                    CollapseLanded::Flat(s) => Ok(s),
                    _ => Err(OpRefusal::Spatial),
                }
            }
        }
    }
}

fn compound(refused: CompoundRefused) -> OpRefusal {
    match refused {
        CompoundRefused::Refused(r) => OpRefusal::Refused(r.refusal.code()),
        CompoundRefused::Broken(_) => OpRefusal::Broken,
    }
}

fn vertex(outcome: Result<VertexOutcome, CompoundRefused>) -> Result<State, OpRefusal> {
    match outcome.map_err(compound)? {
        VertexOutcome::Landed(f) => Ok(f.state),
        VertexOutcome::ChooseOrder(_) => Err(OpRefusal::Undecided),
    }
}

fn stored_openings(openings: &[SeenOpening], flipped: bool) -> Vec<StoredOpening> {
    openings
        .iter()
        .map(|o| StoredOpening {
            upper: if flipped {
                o.below.clone()
            } else {
                o.above.clone()
            },
        })
        .collect()
}

/// Sheet names read in one state.
struct Resolver<'a> {
    state: &'a State,
}

impl Resolver<'_> {
    fn image(&self, p: Point) -> Result<Point, OpRefusal> {
        self.state
            .resolve_point(p)
            .ok_or(OpRefusal::Unnamed("sheet point"))
    }

    fn line(&self, t: &Through) -> Result<Line, OpRefusal> {
        Line::from_points(self.image(t.a)?, self.image(t.b)?).ok_or(OpRefusal::Unnamed("line"))
    }

    fn line_and_side(&self, t: &Through, toward: Point) -> Result<(Line, Side), OpRefusal> {
        let line = self.line(t)?;
        let side = Side::of_point(&line, self.image(toward)?).ok_or(OpRefusal::Unnamed("side"))?;
        Ok((line, side))
    }

    fn heading(&self, h: &Heading) -> Result<[f64; 2], OpRefusal> {
        let face = *self
            .state
            .faces_holding(h.on)
            .first()
            .ok_or(OpRefusal::Unnamed("heading"))?;
        let t = self
            .state
            .isometry(face)
            .ok_or(OpRefusal::Unnamed("heading"))?;
        Ok(linear(&t, h.along))
    }
}
