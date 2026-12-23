//! The sequencer's one entry point: search backwards from the finished form
//! ([`crate::search`]), choose where the plan starts (spec 6.3), assemble and
//! prove it ([`crate::assemble`]), and count what explains each folded
//! crease.
//!
//! **Where the plan starts.** Among the states the search reached, the best
//! by spec 6.2's "best": the most of the finished form's folded creases
//! explained by proven named moves, then the fewest steps. A flat sheet
//! starts from the blank sheet, a known base from its stored sequence, and
//! any other state from a guided collapse; a state the guided collapse
//! cannot reach gives way to the next best. A collapse, and the moves inside
//! a base, are never counted as named moves found by the search (spec R5):
//! a finished crease the start already has, with its letter, is explained by
//! the base or the collapse, and every other one by the moves.
//!
//! A plan whose final proof fails is `failed` with the reason. It is a defect
//! in the code, not a missing move (spec 8.3).

use std::sync::OnceLock;
use std::time::Duration;

use oristudio_fold::{CompletionLimits, CreaseKind, FOLD_ENGINE_VERSION, State};

use crate::assemble::{COLLAPSE_ORDERS, PathStep, Start, assemble};
use crate::bases::{BaseError, KnownBases};
use crate::digest::StateRef;
use crate::family::Family;
use crate::final_proof::{ProofFailure, ProofStep, Replayed, final_proof};
use crate::forms::FinishedForm;
use crate::guided::guided_collapse;
use crate::plan::{
    FinalProof, PLAN_VERSION, Plan, PlanStatus, StepKind, Stop, StopReason, StopRule, Summary,
    TOOL_VERSION,
};
use crate::plan_op::OpRefusal;
use crate::search::{Node, SearchResult, Searched, search};

/// Spec 6.2: the default is 60 seconds and 20,000 states per layer order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub max_states: u64,
    pub time_budget: Duration,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            max_states: 20_000,
            time_budget: Duration::from_secs(60),
        }
    }
}

/// Milliseconds from any fixed start. The library never reads a wall clock
/// (`std::time::Instant` panics on `wasm32-unknown-unknown`); the caller
/// supplies one.
pub trait Clock {
    fn now_ms(&self) -> f64;
}

/// A plan, and the state the search stopped at when it stopped short of a
/// flat sheet or a known base, for the report's pictures.
#[derive(Debug, Clone)]
pub struct Sequenced {
    pub plan: Plan,
    pub stopped_at: Option<State>,
}

/// Replay a plan document from its blank sheet and require the finished
/// form at the end (spec 6.6): the final proof, run on a stored plan.
pub fn reprove(plan: &Plan, form: &FinishedForm) -> Result<Replayed, ProofFailure> {
    let blank =
        State::flat(form.state.sheet().clone(), plan.start).map_err(|r| ProofFailure::Refused {
            step: 0,
            refusal: OpRefusal::Refused(r.code()),
        })?;
    let steps: Vec<ProofStep<'_>> = plan
        .steps
        .iter()
        .map(|step| ProofStep {
            op: step.op(),
            lands: None,
        })
        .collect();
    final_proof(&blank, &steps, &form.state, &plan.flat_lines)
}

/// Sequence one finished form.
pub fn plan(form: &FinishedForm, limits: &Limits, clock: &dyn Clock) -> Plan {
    sequence(form, limits, clock).plan
}

/// Sequence one finished form, keeping the state the search stopped at.
pub fn sequence(form: &FinishedForm, limits: &Limits, clock: &dyn Clock) -> Sequenced {
    let started = clock.now_ms();
    let bases = known_bases().as_ref().ok();
    let searched = search(&form.state, &form.flat_lines, bases, limits, clock);
    complete(form, searched, started, clock)
}

/// The part of [`sequence`] after the search, which `started_ms` began:
/// choose where the plan starts, assemble and prove it.
///
/// When the best start does not assemble, the finished form's own collapse
/// is tried next: the plan the build without the move search makes, so the
/// search never leaves a pattern with no plan that build would give.
pub fn complete(
    form: &FinishedForm,
    searched: SearchResult,
    started_ms: f64,
    clock: &dyn Clock,
) -> Sequenced {
    let finished = folded_creases(&form.state);

    // Where a plan may start, by the creases it leaves to a guided collapse
    // (none from a flat sheet or a known base), then by its steps, as
    // `harness::best_order` ranks whole plans.
    let mut ranked: Vec<(usize, usize, usize, usize)> = searched
        .nodes
        .iter()
        .enumerate()
        .map(|(id, node)| {
            let by_moves = finished.len() - present(node, &finished);
            let step_by_step = if node.is_flat() || node.base.is_some() {
                finished.len()
            } else {
                by_moves
            };
            let steps = node.moves + usize::from(!node.is_flat());
            (step_by_step, by_moves, steps, id)
        })
        .collect();
    ranked
        .sort_by_key(|&(step_by_step, _, steps, id)| (std::cmp::Reverse(step_by_step), steps, id));

    let mut collapse_refused = None;
    let mut unassembled: Option<Sequenced> = None;
    for &(_, by_moves, _, id) in &ranked {
        let node = &searched.nodes[id];
        if unassembled.is_some() && node.link.is_some() {
            continue;
        }
        let path = path(&searched.nodes, id);
        let collapse;
        let creases;
        let start = if node.is_flat() {
            Start::Flat
        } else if let Some(base) = &node.base {
            Start::Base {
                base: base.base,
                sequence: &base.sequence,
                lands: &node.state,
            }
        } else {
            match guided_collapse(&node.state, COLLAPSE_ORDERS, &CompletionLimits::default()) {
                Ok(found) => {
                    collapse = found;
                    creases = [
                        collapse.sharpen.mountains.clone(),
                        collapse.sharpen.valleys.clone(),
                    ]
                    .concat();
                    Start::Collapse {
                        op: &collapse.op,
                        creases: &creases,
                        order: &collapse.order,
                        lands: &node.state,
                    }
                }
                Err(refused) => {
                    collapse_refused.get_or_insert(refused.to_string());
                    continue;
                }
            }
        };
        let assembled = assemble(&form.state, &form.flat_lines, &start, &path);
        let complete = matches!(start, Start::Flat | Start::Base { .. });
        let mut plan = empty(form, searched.states, elapsed(clock, started_ms));
        plan.stop = (!complete).then(|| Stop {
            at: StateRef::of(&node.state),
            rule: stop_rule(node),
        });
        match assembled {
            Ok(assembled) => {
                let present = finished.len() - by_moves;
                plan.status = match start {
                    Start::Flat | Start::Base { .. } => PlanStatus::MoveByMove,
                    Start::Collapse { .. } if node.moves > 0 => PlanStatus::CollapseThenMoves,
                    Start::Collapse { .. } => PlanStatus::CollapseOnly,
                };
                plan.summary.by_moves = by_moves;
                match start {
                    Start::Flat => {}
                    Start::Base { .. } => plan.summary.by_bases = present,
                    Start::Collapse { .. } => plan.summary.by_collapse = present,
                }
                plan.summary.stop_reason = if complete {
                    StopReason::Complete
                } else {
                    searched.stop_reason
                };
                plan.summary.final_proof = FinalProof::Passed;
                plan.summary.unresolved_creases = assembled
                    .steps
                    .iter()
                    .filter(|s| {
                        matches!(s.kind(), StepKind::Move { .. } | StepKind::Repeat { .. })
                            && s.locating().is_none()
                    })
                    .count();
                plan.start = assembled.start;
                plan.steps = assembled.steps;
                plan.creasing = assembled.creasing;
                plan.judgement_folds = assembled.judged;
            }
            Err(error) => {
                plan.summary.final_proof = if error.is_proof() {
                    FinalProof::Failed
                } else {
                    FinalProof::NotRun
                };
                plan.summary.stop_reason = StopReason::FinalProofFailed;
                plan.failure = Some(error.to_string());
            }
        }
        let sequenced = Sequenced {
            stopped_at: (!complete).then(|| node.state.clone()),
            plan,
        };
        if sequenced.plan.status != PlanStatus::Failed {
            return sequenced;
        }
        unassembled.get_or_insert(sequenced);
    }
    if let Some(unassembled) = unassembled {
        return unassembled;
    }
    let mut plan = empty(form, searched.states, elapsed(clock, started_ms));
    plan.failure = Some(format!(
        "no state the search reached has a guided collapse: {}",
        collapse_refused.unwrap_or_else(|| "none tried".to_string())
    ));
    plan.summary.stop_reason = searched.stop_reason;
    Sequenced {
        plan,
        stopped_at: Some(form.state.clone()),
    }
}

fn empty(form: &FinishedForm, states: u64, time_ms: u64) -> Plan {
    let counts = form.state.crease_counts();
    Plan {
        version: PLAN_VERSION,
        tool_version: TOOL_VERSION.to_string(),
        engine_version: FOLD_ENGINE_VERSION,
        input_hash: form.input_hash.clone(),
        order: form.choice.clone(),
        status: PlanStatus::Failed,
        start: oristudio_fold::StartSide::Front,
        steps: Vec::new(),
        creasing: None,
        flat_lines: form.flat_lines.clone(),
        summary: Summary {
            folded_creases: counts.mountain + counts.valley,
            by_moves: 0,
            by_bases: 0,
            by_collapse: 0,
            final_proof: FinalProof::NotRun,
            unresolved_creases: 0,
            time_ms,
            states_searched: states,
            stop_reason: StopReason::Exhausted,
        },
        stop: None,
        refusal: None,
        judgement_folds: Vec::new(),
        failure: None,
    }
}

fn elapsed(clock: &dyn Clock, since: f64) -> u64 {
    (clock.now_ms() - since).max(0.0) as u64
}

/// The known bases, replayed once per process.
pub fn known_bases() -> &'static Result<KnownBases, BaseError> {
    static BASES: OnceLock<Result<KnownBases, BaseError>> = OnceLock::new();
    BASES.get_or_init(KnownBases::load)
}

/// The finished form's folded creases: a point inside each, and its kind.
fn folded_creases(state: &State) -> Vec<([f64; 2], CreaseKind)> {
    state
        .creases()
        .iter()
        .filter(|c| c.kind.is_folded())
        .map(|c| {
            let [a, b] = c.vertices.map(|v| state.vertices()[v.0 as usize]);
            ([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0], c.kind)
        })
        .collect()
}

/// How many of the finished form's folded creases the node already has,
/// with their letters.
fn present(node: &Node, finished: &[([f64; 2], CreaseKind)]) -> usize {
    finished
        .iter()
        .filter(|(at, kind)| node.state.crease_at(*at).is_some_and(|c| c.kind == *kind))
        .count()
}

/// The search steps from `id` to the finished form, in folding order.
fn path(nodes: &[Node], id: usize) -> Vec<PathStep<'_>> {
    let mut out = Vec::new();
    let mut at = id;
    while let Some(link) = &nodes[at].link {
        let moves = link
            .moves
            .iter()
            .enumerate()
            .map(|(k, candidate)| {
                let lands = match link.moves.get(k + 1) {
                    Some(next) => &next.parent,
                    None => &nodes[link.toward].state,
                };
                (candidate, lands)
            })
            .collect();
        out.push(PathStep { moves });
        at = link.toward;
    }
    out
}

fn stop_rule(node: &Node) -> StopRule {
    let families = Family::ALL.iter().map(|f| f.name().to_string()).collect();
    match node.searched {
        Searched::NoMove => StopRule::NoProvenMove { families },
        Searched::AllVisited => StopRule::AllVisited { families },
        Searched::Expanded => StopRule::NoCollapsePast,
        Searched::NotYet => StopRule::Limit,
    }
}
