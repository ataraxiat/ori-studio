//! From a searched path to a proven plan (spec 6.5 to 6.7).
//!
//! The steps go in replay order: the precreases, then the known base or the
//! guided collapse, then the moves, with a turn-over wherever the next move
//! was written for the other side of the paper. Every operation is named by
//! the sheet ([`PlanOp`]) and the whole plan is replayed from a blank sheet
//! ([`final_proof`]) before anything is read from it.
//!
//! **Locating creases.** Each fold line is located on the replay's state
//! before it, not the search's (a search state keeps, as a flat crease, every
//! line it unfolded, which the paper does not have yet). A line already on
//! the model is found as it is; otherwise the folded model is searched for
//! an exact construction (group 1). A move with neither has its creases
//! precreased on the flat sheet instead (group 2), with those a guided
//! collapse needs, by the References planner run on those lines only; the
//! planner labels what it cannot make exactly (group 3). A precrease changes
//! the replay, so the rounds repeat until no line moves, at most
//! [`ROUNDS`].

use oristudio_fold::anchor::SheetSegment;
use oristudio_fold::landmarks::SegmentKind;
use oristudio_fold::{
    CompletionLimits, Direction, Extent, Placement, PlainFold, Seed, Side, StartSide, State,
};
use oristudio_geometry::Line;

use crate::creasing::{
    CreasingPlan, FoldTarget, How, Lettering, Made, PaperSide, Part, PrecreaseOptions, Requested,
    Role, StepId, Taint, find_reference, judge_on_folded, plan_precreases,
};
use crate::digest::StateRef;
use crate::family::Candidate;
use crate::final_proof::{ProofFailure, ProofStep, Replayed, final_proof};
use crate::guided::{WorkingOrder, collapse_on};
use crate::plan::{
    CreaseChange, CreaseRef, JudgementFold, KnownBase, Locating, Reference, ReferenceKind, Step,
    StepKind,
};
use crate::plan_op::{EngineOp, OpRefusal, PlanOp, PlanSequence, Through};

type Point = [f64; 2];

/// Spec 6.5: at most this many crease-locating rounds.
pub const ROUNDS: usize = 5;

/// Orders of a guided collapse tried for the target's.
pub const COLLAPSE_ORDERS: usize = 16;

/// Where the plan starts before its moves.
#[derive(Debug, Clone)]
pub enum Start<'a> {
    /// The blank sheet.
    Flat,
    /// A known base's stored sequence, landing `lands`.
    Base {
        base: KnownBase,
        sequence: &'a PlanSequence,
        lands: &'a State,
    },
    /// A guided collapse from the creased sheet, landing `lands`.
    Collapse {
        op: &'a PlanOp,
        creases: &'a [SheetSegment],
        order: &'a WorkingOrder,
        lands: &'a State,
    },
}

/// One search step: the moves in folding order (a symmetric group has more
/// than one), and the state each lands, as the search proved it.
#[derive(Debug, Clone)]
pub struct PathStep<'a> {
    pub moves: Vec<(&'a Candidate, &'a State)>,
}

/// A proven plan's steps, its creasing plan, and the replay that proved it.
#[derive(Debug, Clone)]
pub struct Assembled {
    pub start: StartSide,
    pub steps: Vec<Step>,
    pub creasing: Option<CreasingPlan>,
    pub replayed: Replayed,
    /// Moves whose fold line is a judgement fold on the folded model, with
    /// why it is not found exactly.
    pub judged: Vec<JudgementFold>,
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum AssemblyError {
    #[error("a move does not name on the sheet: {0}")]
    Name(OpRefusal),
    #[error("the precrease planner refused: {0}")]
    Precrease(String),
    #[error("a precrease does not land on the flat sheet")]
    PrecreaseLanding,
    #[error("the sheet is not a rectangle the precrease planner takes")]
    Sheet,
    #[error("final proof: {0}")]
    Proof(#[from] ProofFailure),
    #[error("a step breaks the plan's rules: {0}")]
    Step(String),
    #[error("the guided collapse does not land on the precreased sheet: {0}")]
    Collapse(String),
}

impl AssemblyError {
    /// Whether the plan's own replay refused it: a final-proof failure.
    pub fn is_proof(&self) -> bool {
        matches!(self, AssemblyError::Proof(_))
    }
}

/// The kind of each operation, before it is located.
#[derive(Debug, Clone)]
enum OpRole {
    Precrease { creasing: StepId },
    Base(KnownBase),
    Collapse,
    Move,
    Repeat { of: usize, copies: usize },
    TurnOver,
}

struct Draft<'s> {
    ops: Vec<PlanOp>,
    roles: Vec<OpRole>,
    lands: Vec<Option<&'s State>>,
}

/// Assemble and prove the plan for `start`, then `path`, ending at
/// `finished`.
///
/// A precrease can break the replay: a flat crease splits a face that a
/// later move names alone (a tuck's target). Lines whose precrease does are
/// left out, one at a time, and their moves stay judgement folds on the
/// folded model, with the replay's reason.
pub fn assemble(
    finished: &State,
    flat_lines: &[SheetSegment],
    start: &Start<'_>,
    path: &[PathStep<'_>],
) -> Result<Assembled, AssemblyError> {
    let side = match start {
        Start::Base { sequence, .. } => sequence.start,
        _ => StartSide::Front,
    };
    let blank = State::flat(finished.sheet().clone(), side).map_err(|_| AssemblyError::Sheet)?;
    let attempt =
        |wanted: &[SheetSegment]| attempt(&blank, finished, flat_lines, start, path, wanted);
    let mut wanted: Vec<SheetSegment> = match start {
        Start::Collapse { creases, .. } => creases.to_vec(),
        _ => Vec::new(),
    };
    let mut refused: Vec<(SheetSegment, String)> = Vec::new();
    let mut current = attempt(&wanted)?;
    for _ in 1..ROUNDS {
        let mut new: Vec<SheetSegment> = Vec::new();
        for segment in current.more.iter().flat_map(|(_, lines)| lines) {
            let known = |w: &SheetSegment| same_line(w, segment);
            if !wanted.iter().any(known)
                && !new.iter().any(known)
                && !refused.iter().any(|(r, _)| known(r))
            {
                new.push(*segment);
            }
        }
        if new.is_empty() {
            break;
        }
        let grown = [wanted.clone(), new.clone()].concat();
        match attempt(&grown) {
            Ok(next) => {
                wanted = grown;
                current = next;
            }
            Err(error) if error.is_proof() => {
                let mut progressed = false;
                for segment in new {
                    let grown = [wanted.clone(), vec![segment]].concat();
                    match attempt(&grown) {
                        Ok(next) => {
                            wanted = grown;
                            current = next;
                            progressed = true;
                        }
                        Err(error) if error.is_proof() => {
                            refused.push((segment, error.to_string()))
                        }
                        Err(error) => return Err(error),
                    }
                }
                if !progressed {
                    break;
                }
            }
            Err(error) => return Err(error),
        }
    }
    let judged = current
        .more
        .iter()
        .map(|(step, lines)| JudgementFold {
            step: *step,
            why: lines
                .iter()
                .find_map(|line| {
                    refused
                        .iter()
                        .find(|(r, _)| same_line(r, line))
                        .map(|(_, why)| {
                            format!("no exact construction on the folded model, and precreasing its line on the flat sheet breaks the replay ({why})")
                        })
                })
                .unwrap_or_else(|| {
                    format!("no exact construction on the folded model, and no locating round left of {ROUNDS}")
                }),
        })
        .collect();
    let mut assembled = current.assembled;
    assembled.start = side;
    assembled.judged = judged;
    Ok(assembled)
}

/// One round: the plan with `wanted` precreased, proven, and each move
/// that is still not located, by its step and the lines it makes.
struct Attempt {
    assembled: Assembled,
    more: Vec<(usize, Vec<SheetSegment>)>,
}

fn attempt(
    blank: &State,
    finished: &State,
    flat_lines: &[SheetSegment],
    start: &Start<'_>,
    path: &[PathStep<'_>],
    wanted: &[SheetSegment],
) -> Result<Attempt, AssemblyError> {
    let creasing = if wanted.is_empty() {
        None
    } else {
        Some(precreases(blank, wanted)?)
    };
    let draft = draft(blank, creasing.as_ref(), wanted, start, path)?;
    let proof: Vec<ProofStep<'_>> = draft
        .ops
        .iter()
        .zip(&draft.lands)
        .map(|(op, lands)| ProofStep { op, lands: *lands })
        .collect();
    let replayed = final_proof(blank, &proof, finished, flat_lines)?;
    let taint = creasing.as_ref().map(Taint::of).unwrap_or_default();
    let mut lettering = Lettering::new();
    if let Some(plan) = &creasing {
        for mark in plan.marks() {
            lettering.letter_for(mark.at);
        }
    }
    let mut steps = Vec::with_capacity(draft.ops.len());
    let mut more = Vec::new();
    for (i, (op, role)) in draft.ops.iter().zip(&draft.roles).enumerate() {
        let (before, after) = (&replayed.states[i], &replayed.states[i + 1]);
        let creases = crease_refs(before, after);
        let locating = match role {
            OpRole::Precrease { creasing: id } => creasing
                .as_ref()
                .and_then(|plan| plan.step(*id))
                .map(|s| Locating::Construction {
                    how: s.how.clone(),
                    step: Some(s.id),
                }),
            OpRole::Collapse | OpRole::TurnOver => None,
            OpRole::Base(_) | OpRole::Move | OpRole::Repeat { .. } => {
                match locate(before, op, &taint, &mut lettering) {
                    Some(found) => Some(found),
                    None => {
                        if matches!(role, OpRole::Move | OpRole::Repeat { .. }) {
                            more.push((
                                i,
                                creases
                                    .iter()
                                    .filter(|c| c.change != CreaseChange::Opened)
                                    .map(|c| SheetSegment::new(c.from, c.to))
                                    .collect(),
                            ));
                        }
                        judge(before, op, &taint, &mut lettering)
                    }
                }
            }
        };
        let kind = match role {
            OpRole::Precrease { .. } => StepKind::Precrease {
                exact: locating.as_ref().is_some_and(Locating::is_exact),
            },
            OpRole::Base(base) => StepKind::Base { base: *base },
            OpRole::Collapse => StepKind::GuidedCollapse {
                order: match start {
                    Start::Collapse { order, .. } => Some((*order).clone()),
                    _ => None,
                },
            },
            OpRole::TurnOver => StepKind::TurnOver,
            OpRole::Move => match op.family() {
                Some(family) => StepKind::Move { family },
                None => return Err(AssemblyError::Step(format!("{op:?} is no move"))),
            },
            OpRole::Repeat { of, copies } => StepKind::Repeat {
                of: *of as u32,
                copies: *copies as u32,
            },
        };
        let references = locating.as_ref().map(references).unwrap_or_default();
        steps.push(
            Step::new(
                kind,
                op.clone(),
                StateRef::of(before),
                StateRef::of(after),
                creases,
                references,
                locating,
            )
            .map_err(AssemblyError::Step)?,
        );
    }
    Ok(Attempt {
        assembled: Assembled {
            start: StartSide::Front,
            steps,
            creasing,
            replayed,
            judged: Vec::new(),
        },
        more,
    })
}

/// The operations in replay order, each with the state the search says it
/// lands, when it says one.
fn draft<'s>(
    blank: &State,
    creasing: Option<&CreasingPlan>,
    wanted: &[SheetSegment],
    start: &Start<'s>,
    path: &[PathStep<'s>],
) -> Result<Draft<'s>, AssemblyError> {
    let mut draft = Draft {
        ops: Vec::new(),
        roles: Vec::new(),
        lands: Vec::new(),
    };
    let mut state = blank.clone();
    let push = |draft: &mut Draft<'s>,
                state: &mut State,
                op: PlanOp,
                role: OpRole,
                lands: Option<&'s State>|
     -> Result<(), AssemblyError> {
        if let Ok(next) = op.apply(state) {
            *state = next;
        }
        draft.ops.push(op);
        draft.roles.push(role);
        draft.lands.push(lands);
        Ok(())
    };
    if let Some(plan) = creasing {
        for step in plan.steps() {
            let made = match step.role {
                Role::Target => Made::Pinches {
                    spans: wanted
                        .iter()
                        .filter(|w| {
                            Line::from_points(w.a, w.b).is_some_and(|l| l.approx_eq(&step.line))
                        })
                        .map(|w| [w.a, w.b])
                        .collect(),
                },
                Role::Helper => step.made.clone(),
            };
            for op in precrease_ops(&state, step.line, &made, step.side)? {
                push(
                    &mut draft,
                    &mut state,
                    op,
                    OpRole::Precrease { creasing: step.id },
                    None,
                )?;
            }
        }
    }
    match start {
        Start::Flat => {}
        Start::Base {
            base,
            sequence,
            lands,
        } => {
            let last = sequence.ops.len().saturating_sub(1);
            for (i, op) in sequence.ops.iter().enumerate() {
                let at = (i == last).then_some(*lands);
                push(&mut draft, &mut state, op.clone(), OpRole::Base(*base), at)?;
            }
        }
        Start::Collapse { op, lands, .. } => {
            let op = collapse_on(
                &state,
                op,
                lands,
                COLLAPSE_ORDERS,
                &CompletionLimits::default(),
            )
            .map_err(|e| AssemblyError::Collapse(e.to_string()))?;
            push(&mut draft, &mut state, op, OpRole::Collapse, Some(*lands))?;
        }
    }
    for step in path {
        let mut first = None;
        for (candidate, lands) in &step.moves {
            let op = PlanOp::name(
                &candidate.parent,
                &EngineOp::from(candidate.forward.clone()),
            )
            .map_err(AssemblyError::Name)?;
            let op = reseat(op, &candidate.parent, &state);
            if let Some(facing) = op.facing()
                && facing.check(&state) == Err(OpRefusal::TurnedOver)
            {
                push(
                    &mut draft,
                    &mut state,
                    PlanOp::TurnOver,
                    OpRole::TurnOver,
                    None,
                )?;
            }
            let role = match first {
                None => {
                    first = Some(draft.ops.len());
                    OpRole::Move
                }
                Some(of) => OpRole::Repeat {
                    of,
                    copies: step.moves.len(),
                },
            };
            push(&mut draft, &mut state, op, role, Some(*lands))?;
        }
    }
    Ok(draft)
}

/// The operation with each point that names a face (a seed's, a tuck's
/// target) moved off any crease the replay has there, within the face of
/// `named_on` it named: a precrease can run through the point the search
/// chose.
fn reseat(op: PlanOp, named_on: &State, replay: &State) -> PlanOp {
    let seat = |p: Point| -> Point {
        if replay.face_at(p).is_some() {
            return p;
        }
        let Some(face) = named_on.face_at(p) else {
            return p;
        };
        for r in [1e-4, 1e-3, 1e-2] {
            for k in 0..8 {
                let angle = f64::from(k) * std::f64::consts::FRAC_PI_4 + 0.3;
                let q = [p[0] + r * angle.cos(), p[1] + r * angle.sin()];
                if named_on.face_at(q) == Some(face) && replay.face_at(q).is_some() {
                    return q;
                }
            }
        }
        p
    };
    let seed = |seed: Seed| match seed {
        Seed::All => Seed::All,
        Seed::Depth { at, layers } => Seed::Depth {
            at: seat(at),
            layers,
        },
        Seed::Flaps { at } => Seed::Flaps {
            at: at.into_iter().map(seat).collect(),
        },
    };
    let placement = |placement: Placement| match placement {
        Placement::OnTop => Placement::OnTop,
        Placement::Over { at } => Placement::Over { at: seat(at) },
        Placement::Under { at } => Placement::Under { at: seat(at) },
    };
    match op {
        PlanOp::Fold {
            line,
            toward,
            direction,
            seed: s,
            placement: p,
            closure,
            facing,
        } => PlanOp::Fold {
            line,
            toward,
            direction,
            seed: seed(s),
            placement: placement(p),
            closure,
            facing,
        },
        PlanOp::Tuck {
            line,
            toward,
            direction,
            seed: s,
            target,
            additional_targets,
            order,
            facing,
        } => PlanOp::Tuck {
            line,
            toward,
            direction,
            seed: seed(s),
            target: seat(target),
            additional_targets: additional_targets.into_iter().map(seat).collect(),
            order,
            facing,
        },
        PlanOp::Reverse {
            line,
            tip,
            anchor,
            kind,
            openings,
            order,
            facing,
        } => PlanOp::Reverse {
            line,
            tip,
            anchor: seed(anchor),
            kind,
            openings,
            order,
            facing,
        },
        PlanOp::Crimp {
            first,
            second,
            tip,
            anchor,
            kind,
            openings,
            order,
            facing,
        } => PlanOp::Crimp {
            first,
            second,
            tip,
            anchor: seed(anchor),
            kind,
            openings,
            order,
            facing,
        },
        PlanOp::Sink {
            line,
            tip,
            anchor,
            kind,
            pocket,
            order,
            facing,
        } => PlanOp::Sink {
            line,
            tip,
            anchor: seed(anchor),
            kind,
            pocket,
            order,
            facing,
        },
        other => other,
    }
}

/// The planner's precreases of the lines through `wanted`, on the flat sheet.
fn precreases(blank: &State, wanted: &[SheetSegment]) -> Result<CreasingPlan, AssemblyError> {
    let outline = blank.sheet().outline();
    let (w, h) = outline
        .iter()
        .fold((0.0f64, 0.0f64), |(w, h), p| (w.max(p[0]), h.max(p[1])));
    let sheet = oristudio_geometry::Sheet::new(w, h).ok_or(AssemblyError::Sheet)?;
    let requested: Vec<Requested> = wanted
        .iter()
        .enumerate()
        .filter_map(|(i, s)| Requested::through(s.a, s.b, i as u32 + 1))
        .collect();
    plan_precreases(sheet, &requested, &PrecreaseOptions::default())
        .map_err(|e| AssemblyError::Precrease(e.to_string()))
}

/// A creasing step as precreases of the flat state: the whole line, or each
/// stretch. A step made with the back up folds the other way from the front.
///
/// A line the pattern needs is creased only along the stretches it is
/// wanted (spec 6.4: the creased sheet has the collapse's creases "and no
/// others"). A whole line would add flat creases across faces a later move
/// names alone, which the engine then refuses (a tuck's target).
fn precrease_ops(
    state: &State,
    line: Line,
    made: &Made,
    side: PaperSide,
) -> Result<Vec<PlanOp>, AssemblyError> {
    let direction = match side {
        PaperSide::Front => Direction::Valley,
        PaperSide::Back => Direction::Mountain,
    };
    let extents: Vec<Extent> = match made {
        Made::Whole => vec![Extent::Whole],
        Made::Pinches { spans } => spans
            .iter()
            .map(|[a, b]| {
                Ok(Extent::Segment {
                    from: state
                        .resolve_point(*a)
                        .ok_or(AssemblyError::PrecreaseLanding)?,
                    to: state
                        .resolve_point(*b)
                        .ok_or(AssemblyError::PrecreaseLanding)?,
                })
            })
            .collect::<Result<_, AssemblyError>>()?,
    };
    let model = model_line(state, line).ok_or(AssemblyError::PrecreaseLanding)?;
    let mut ops = Vec::with_capacity(extents.len());
    for extent in extents {
        let op = [Side::Positive, Side::Negative]
            .into_iter()
            .map(|side| {
                EngineOp::Precrease(
                    PlainFold::new(model, side, direction).with_seed(Seed::All),
                    extent,
                )
            })
            .find(|engine| engine.apply(state).is_ok())
            .ok_or(AssemblyError::PrecreaseLanding)?;
        ops.push(PlanOp::name(state, &op).map_err(AssemblyError::Name)?);
    }
    Ok(ops)
}

/// A sheet line in the model frame of a state where the sheet lies flat.
fn model_line(state: &State, line: Line) -> Option<Line> {
    let a = line.point_at(-1.0);
    let b = line.point_at(1.0);
    let face = state.root();
    let t = state.isometry(face)?;
    Line::from_points(t.apply(a), t.apply(b))
}

/// The fold line of an operation that folds along one, as two sheet points.
fn fold_line(op: &PlanOp) -> Option<Through> {
    match op {
        PlanOp::Fold { line, .. }
        | PlanOp::Precrease { line, .. }
        | PlanOp::Reverse { line, .. }
        | PlanOp::Tuck { line, .. }
        | PlanOp::Sink { line, .. } => Some(*line),
        _ => None,
    }
}

/// How the folder finds the operation's line on `state`: already a line of
/// the model, or an exact construction on it.
fn locate(
    state: &State,
    op: &PlanOp,
    taint: &Taint,
    lettering: &mut Lettering,
) -> Option<Locating> {
    let line = fold_line(op)?;
    let model = Line::from_points(state.resolve_point(line.a)?, state.resolve_point(line.b)?)?;
    let landmarks = state.landmarks(&[]);
    if let Some(on) = landmarks.line_of(&model) {
        let segment = on
            .segments
            .iter()
            .filter_map(|&i| landmarks.segments.get(i))
            .min_by_key(|s| s.visible.is_empty())?;
        let ends = [segment.sheet.a, segment.sheet.b];
        let part = match segment.kind {
            SegmentKind::RawEdge => Part::Edge {
                side: None,
                segment: ends,
            },
            SegmentKind::Bend | SegmentKind::Crease => Part::Crease {
                made_by: None,
                segment: ends,
            },
        };
        return Some(Locating::Existing { part });
    }
    if let Some(mark) = landmarks
        .crease_marks
        .iter()
        .find(|m| Line::from_points(m.at[0], m.at[1]).is_some_and(|l| l.approx_eq(&model)))
    {
        return Some(Locating::Existing {
            part: Part::Crease {
                made_by: None,
                segment: [mark.sheet.a, mark.sheet.b],
            },
        });
    }
    find_reference(
        state,
        &FoldTarget::Sheet {
            a: line.a,
            b: line.b,
        },
        taint,
        lettering,
    )
    .filter(|located| located.how.is_exact())
    .map(|located| Locating::Construction {
        how: located.how,
        step: None,
    })
}

/// Group 3 on the folded model: the closest construction, labelled with its
/// error, or "By eye". The replay still folds the exact line.
fn judge(state: &State, op: &PlanOp, taint: &Taint, lettering: &mut Lettering) -> Option<Locating> {
    let line = fold_line(op)?;
    judge_on_folded(
        state,
        &FoldTarget::Sheet {
            a: line.a,
            b: line.b,
        },
        taint,
        PrecreaseOptions::default().approximate_limit_percent,
        lettering,
    )
    .map(|located| Locating::Construction {
        how: located.how,
        step: None,
    })
}

fn references(locating: &Locating) -> Vec<Reference> {
    let parts: Vec<&Part> = match locating {
        Locating::Existing { part } => vec![part],
        Locating::Construction { how, .. } => match how {
            How::Exact { construction } | How::Approximate { construction, .. } => {
                construction.inputs().iter().collect()
            }
            How::Press { along } => vec![along],
            How::ByEye => Vec::new(),
        },
    };
    parts
        .into_iter()
        .map(|part| Reference {
            kind: match part {
                Part::Edge { .. } => ReferenceKind::Edge,
                Part::Corner { .. } => ReferenceKind::Corner,
                Part::Crease { .. } => ReferenceKind::Crease,
                Part::Point { .. } => ReferenceKind::Point,
                Part::Flap { .. } => ReferenceKind::Flap,
            },
            name: part.name(),
        })
        .collect()
}

/// What the step did to the creases, by geometry.
fn crease_refs(before: &State, after: &State) -> Vec<CreaseRef> {
    let diff = before.crease_diff(after);
    let ends = |id| {
        after.creases().iter().find(|c| c.id == id).map(|c| {
            let [a, b] = c.vertices.map(|v| after.vertices()[v.0 as usize]);
            (a, b)
        })
    };
    let mut out = Vec::new();
    let lists = [
        (&diff.added, CreaseChange::Made),
        (&diff.reversed, CreaseChange::Reversed),
        (&diff.unfolded, CreaseChange::Opened),
    ];
    for (ids, change) in lists {
        for &id in ids {
            if let Some((from, to)) = ends(id) {
                out.push(CreaseRef { from, to, change });
            }
        }
    }
    for refold in &diff.refolded {
        if let Some((from, to)) = ends(refold.edge) {
            out.push(CreaseRef {
                from,
                to,
                change: CreaseChange::Restored,
            });
        }
    }
    out
}

fn same_line(a: &SheetSegment, b: &SheetSegment) -> bool {
    match (Line::from_points(a.a, a.b), Line::from_points(b.a, b.b)) {
        (Some(x), Some(y)) => x.approx_eq(&y),
        _ => false,
    }
}
