//! Spec 6.2 step 4: a candidate parent is proven only by the engine's real
//! move landing on the child.
//!
//! A compound move does not always land at once: it may ask for an order
//! (`ChooseOrder`), a reverse fold's or crimp's opening (`ChooseOpening`) or
//! a closed sink's pocket (`ChoosePocket`). Each such question is answered
//! every way, up to a cap, and each landing is compared with the child. The
//! proven operation carries the answers the engine stored, so a replay lands
//! the same state.

use oristudio_fold::{
    Completions, CompoundRefused, CrimpFold, CrimpOutcome, FoldRefusal, PlainFold, ReverseAnalysis,
    ReverseChoices, ReverseFold, ReverseOutcome, SinkChoices, SinkFold, SinkOutcome, Squash, State,
    StoredOpening, TuckChoices, TuckFold, TuckOutcome, VertexChoices, VertexOutcome,
};

use crate::equality::{FormDifference, Mode, same_form};

/// A forward operation as a replay performs it: the move, and the choices
/// that pick one of its landings (empty until a landing is chosen).
#[derive(Debug, Clone, PartialEq)]
pub enum Forward {
    Plain(PlainFold),
    Reverse(ReverseFold, ReverseChoices),
    Crimp(CrimpFold, ReverseChoices),
    Tuck(TuckFold, TuckChoices),
    Sink(SinkFold, SinkChoices),
    Squash(Squash, VertexChoices),
}

/// A forward operation that lands on the child, with the state it lands.
#[derive(Debug, Clone)]
pub struct Proven {
    pub forward: Forward,
    pub state: State,
}

/// Why a forward operation does not prove a parent.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Unproven {
    /// The engine refused the move, with its code.
    #[error("the engine refuses the move ({0})")]
    Refused(&'static str),
    /// It landed, but no landing is the child: the first landing's
    /// difference.
    #[error("{landings} landing(s), none the child; the first: {first}")]
    Differs {
        landings: usize,
        first: FormDifference,
    },
}

/// One answer of the engine to a forward operation with some choices.
enum Answer<C> {
    Landed(State, C),
    /// Each order of a `ChooseOrder`, picked, with the choices it stores.
    Orders(Vec<Result<(State, C), FoldRefusal>>),
    /// Choices to try instead: each opening or pocket.
    Ask(Vec<C>),
}

/// Prove `forward` from `parent` to `child`: some landing of it, with its
/// questions answered (at most `cap` ways each), is `child`'s form.
pub fn prove(
    parent: &State,
    forward: &Forward,
    child: &State,
    cap: usize,
) -> Result<Proven, Unproven> {
    let landings = forward.landings(parent, cap)?;
    let mut first = None;
    for (forward, state) in &landings {
        match same_form(state, child, Mode::Search) {
            Ok(()) => {
                return Ok(Proven {
                    forward: forward.clone(),
                    state: state.clone(),
                });
            }
            Err(difference) => {
                first.get_or_insert(difference);
            }
        }
    }
    match first {
        Some(first) => Err(Unproven::Differs {
            landings: landings.len(),
            first,
        }),
        None => Err(Unproven::Refused("no_landing")),
    }
}

impl Forward {
    /// Every state the operation lands from `parent`, each with the
    /// operation whose choices replay to it: one per order of a
    /// `ChooseOrder`, and per opening or pocket asked for, at most `cap` of
    /// each, in the engine's order.
    pub fn landings(&self, parent: &State, cap: usize) -> Result<Vec<(Forward, State)>, Unproven> {
        match self {
            Forward::Plain(op) => parent
                .fold(op)
                .map(|folded| vec![(self.clone(), folded.state)])
                .map_err(|refused| Unproven::Refused(refused.refusal.code())),
            Forward::Reverse(op, choices) => explore(choices, |c| {
                Ok(match parent.reverse_fold(op, c)? {
                    ReverseOutcome::Landed(f) => Answer::Landed(f.state, f.report.stored),
                    ReverseOutcome::ChooseOrder(choice) => Answer::Orders(
                        picks(choice.completions(), cap)
                            .map(|p| choice.pick(&p).map(|f| (f.state, f.report.stored)))
                            .collect(),
                    ),
                    ReverseOutcome::ChooseOpening(analysis) => {
                        Answer::Ask(openings(&analysis, cap))
                    }
                })
            })
            .map(|found| wrap(found, |c| Forward::Reverse(op.clone(), c))),
            Forward::Crimp(op, choices) => explore(choices, |c| {
                Ok(match parent.crimp_fold(op, c)? {
                    CrimpOutcome::Landed(f) => Answer::Landed(f.state, f.report.stored),
                    CrimpOutcome::ChooseOrder(choice) => Answer::Orders(
                        picks(choice.completions(), cap)
                            .map(|p| choice.pick(&p).map(|f| (f.state, f.report.stored)))
                            .collect(),
                    ),
                    CrimpOutcome::ChooseOpening(analysis) => {
                        Answer::Ask(openings(&analysis.tip, cap))
                    }
                })
            })
            .map(|found| wrap(found, |c| Forward::Crimp(op.clone(), c))),
            Forward::Tuck(op, choices) => explore(choices, |c| {
                Ok(match parent.tuck_fold(op, c)? {
                    TuckOutcome::Landed(f) => Answer::Landed(f.state, f.report.stored),
                    TuckOutcome::ChooseOrder(choice) => Answer::Orders(
                        picks(choice.completions(), cap)
                            .map(|p| choice.pick(&p).map(|f| (f.state, f.report.stored)))
                            .collect(),
                    ),
                })
            })
            .map(|found| wrap(found, |c| Forward::Tuck(op.clone(), c))),
            Forward::Sink(op, choices) => explore(choices, |c| {
                Ok(match parent.sink(op, c)? {
                    SinkOutcome::Landed(f) => Answer::Landed(f.state, f.report.stored),
                    SinkOutcome::ChooseOrder(choice) => Answer::Orders(
                        picks(choice.completions(), cap)
                            .map(|p| choice.pick(&p).map(|f| (f.state, f.report.stored)))
                            .collect(),
                    ),
                    SinkOutcome::ChoosePocket(point) => Answer::Ask(
                        point
                            .pockets
                            .iter()
                            .take(cap)
                            .map(|pocket| SinkChoices {
                                pocket: Some(pocket.stored.clone()),
                                order: None,
                            })
                            .collect(),
                    ),
                })
            })
            .map(|found| wrap(found, |c| Forward::Sink(op.clone(), c))),
            Forward::Squash(op, choices) => explore(choices, |c| {
                Ok(match parent.squash(op, c)? {
                    VertexOutcome::Landed(f) => Answer::Landed(f.state, f.report.stored),
                    VertexOutcome::ChooseOrder(choice) => Answer::Orders(
                        picks(choice.completions(), cap)
                            .map(|p| choice.pick(&p).map(|f| (f.state, f.report.stored)))
                            .collect(),
                    ),
                })
            })
            .map(|found| wrap(found, |c| Forward::Squash(op.clone(), c))),
        }
    }
}

fn wrap<C>(found: Vec<(C, State)>, forward: impl Fn(C) -> Forward) -> Vec<(Forward, State)> {
    found
        .into_iter()
        .map(|(choices, state)| (forward(choices), state))
        .collect()
}

/// Ask the engine with `start`, then with every choice set it asks back for
/// (once: an answer to its question is not questioned again), collecting
/// each landing.
fn explore<C: Clone>(
    start: &C,
    call: impl Fn(&C) -> Result<Answer<C>, CompoundRefused>,
) -> Result<Vec<(C, State)>, Unproven> {
    let mut found = Vec::new();
    let mut asked = vec![start.clone()];
    let mut first = true;
    let mut refusal = None;
    while let Some(choices) = asked.pop() {
        match call(&choices) {
            Ok(Answer::Landed(state, stored)) => found.push((stored, state)),
            Ok(Answer::Orders(picked)) => {
                found.extend(picked.into_iter().flatten().map(|(s, c)| (c, s)));
            }
            Ok(Answer::Ask(more)) if first => asked.extend(more.into_iter().rev()),
            Ok(Answer::Ask(_)) => {}
            Err(refused) => {
                refusal.get_or_insert(refused);
            }
        }
        first = false;
    }
    match (found.is_empty(), refusal) {
        (true, Some(refused)) => Err(Unproven::Refused(refused_code(&refused))),
        _ => Ok(found),
    }
}

fn refused_code(refused: &CompoundRefused) -> &'static str {
    match refused {
        CompoundRefused::Refused(r) => r.refusal.code(),
        CompoundRefused::Broken(_) => "broken_choice",
    }
}

/// The first `cap` picks of a completion, in its enumeration order.
fn picks(completions: &Completions, cap: usize) -> impl Iterator<Item = Vec<usize>> {
    completions.picks(cap.max(1)).0.into_iter()
}

/// One opening per flap that opens more than one way, every combination,
/// at most `cap`.
fn openings(analysis: &ReverseAnalysis, cap: usize) -> Vec<ReverseChoices> {
    let mut combinations: Vec<Vec<StoredOpening>> = vec![Vec::new()];
    for flap in analysis.flaps.iter().filter(|f| f.openings.len() > 1) {
        combinations = combinations
            .into_iter()
            .flat_map(|chosen| {
                flap.openings.iter().map(move |opening| {
                    let mut next = chosen.clone();
                    next.push(opening.stored.clone());
                    next
                })
            })
            .take(cap.max(1))
            .collect();
    }
    combinations
        .into_iter()
        .map(|openings| ReverseChoices {
            openings,
            order: None,
        })
        .collect()
}
