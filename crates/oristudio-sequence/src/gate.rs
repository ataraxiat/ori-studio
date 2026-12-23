//! The move-by-move gate (spec 8.3) and the guided-collapse gate (spec 8.4)
//! for one benchmark, as code.
//!
//! A pattern passes if any tried order passes. A plan passes only if its
//! status is the one the gate needs, the final proof ran and passed, every
//! precrease has a folding construction or an honest label and every fold
//! line is located, and it finished within five minutes.

use crate::corpus::Benchmark;
use crate::harness::{PatternOutcome, PatternReport};
use crate::plan::{FinalProof, Plan, PlanStatus, StepKind};

/// Five minutes per layer order on the build machine.
pub const TIME_LIMIT_MS: u64 = 5 * 60 * 1000;

/// The index of a passing order, or why the best one did not pass.
pub fn evaluate(benchmark: Benchmark, report: &PatternReport) -> Result<usize, String> {
    evaluate_with(report, |plan| check(benchmark, plan))
}

/// [`evaluate`] for the guided-collapse gate, which is the same for every
/// benchmark.
pub fn evaluate_guided(report: &PatternReport) -> Result<usize, String> {
    evaluate_with(report, check_guided)
}

fn evaluate_with(
    report: &PatternReport,
    check: impl Fn(&Plan) -> Result<(), String>,
) -> Result<usize, String> {
    let sequenced = match &report.outcome {
        PatternOutcome::Sequenced(sequenced) => sequenced,
        PatternOutcome::Missing { reason } => return Err(format!("not run: {reason}")),
        PatternOutcome::Refused { refusal, .. } => {
            return Err(format!("no finished form: {refusal}"));
        }
    };
    let mut verdicts = sequenced
        .orders
        .iter()
        .map(|order| (order.index, check(&order.plan)));
    let mut first_failure: Option<String> = None;
    for (index, verdict) in verdicts.by_ref() {
        match verdict {
            Ok(()) => return Ok(index),
            Err(why) => {
                first_failure.get_or_insert(format!("order {index}: {why}"));
            }
        }
    }
    let tried = sequenced.orders.len();
    let best = sequenced
        .best
        .map(|b| format!("order {}", sequenced.orders[b].index))
        .unwrap_or_else(|| "none".into());
    Err(format!(
        "no order of {tried} passes (best: {best}); first: {}",
        first_failure.unwrap_or_else(|| "no orders".into())
    ))
}

pub fn check(benchmark: Benchmark, plan: &Plan) -> Result<(), String> {
    let status = plan.status;
    let wanted = match benchmark {
        Benchmark::Modern => {
            let named = plan.moves().count();
            match status {
                PlanStatus::MoveByMove => Ok(()),
                PlanStatus::CollapseThenMoves if named >= 2 => Ok(()),
                PlanStatus::CollapseThenMoves => Err(format!(
                    "collapse_then_moves with {named} proven named moves, wanted at least 2"
                )),
                other => Err(status_error(
                    other,
                    "move_by_move or collapse_then_moves",
                    plan,
                )),
            }
        }
        Benchmark::Crane => match status {
            PlanStatus::MoveByMove => {
                let in_bird = plan.bases().any(|b| b == crate::plan::KnownBase::Bird);
                let petal = plan.moves().any(|m| m == crate::plan::MoveFamily::Petal);
                let reverse = plan.moves().any(|m| m.is_reverse());
                // A bird base holds the petal folds; the crane's reverse folds
                // (neck, tail, head) come after it and must be named moves.
                if (in_bird || petal) && reverse {
                    Ok(())
                } else {
                    Err("move_by_move, but the reverse folds, or the petal folds outside a matched bird base, are not named moves".into())
                }
            }
            other => Err(status_error(other, "move_by_move", plan)),
        },
        Benchmark::Kabuto | Benchmark::FrogLily => match status {
            PlanStatus::MoveByMove => Ok(()),
            other => Err(status_error(other, "move_by_move", plan)),
        },
    };
    wanted?;
    honest(plan)
}

/// Spec 8.4: the plan is one guided collapse after the precreases
/// (`collapse_only`), or a known base's stored sequence (`move_by_move`).
pub fn check_guided(plan: &Plan) -> Result<(), String> {
    match plan.status {
        PlanStatus::CollapseOnly | PlanStatus::MoveByMove => honest(plan),
        other => Err(status_error(other, "collapse_only or move_by_move", plan)),
    }
}

/// What every passing plan needs, whatever its status.
fn honest(plan: &Plan) -> Result<(), String> {
    if plan.summary.final_proof != FinalProof::Passed {
        return Err(format!(
            "final proof is {:?}, wanted Passed",
            plan.summary.final_proof
        ));
    }
    let unlocated = plan
        .steps
        .iter()
        .filter(|s| matches!(s.kind(), StepKind::Precrease { .. }) && s.locating().is_none())
        .count();
    if unlocated > 0 || plan.summary.unresolved_creases > 0 {
        return Err(format!(
            "{unlocated} precreases without a construction or label, {} fold lines unresolved",
            plan.summary.unresolved_creases
        ));
    }
    if plan.summary.time_ms > TIME_LIMIT_MS {
        return Err(format!(
            "took {} ms, over the {TIME_LIMIT_MS} ms limit",
            plan.summary.time_ms
        ));
    }
    Ok(())
}

fn status_error(status: PlanStatus, wanted: &str, plan: &Plan) -> String {
    format!(
        "status {} (stop reason {}), wanted {wanted}",
        status.as_str(),
        plan.summary.stop_reason.as_str()
    )
}
