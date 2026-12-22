//! The sequencer's one entry point.
//!
//! Search is not built yet (Phase 2 onward). [`plan`] says so: it returns a
//! `failed` plan whose stop reason is `not_implemented`, with no steps. A
//! plan with invented steps would be worse than none.

use std::time::Duration;

use oristudio_fold::FOLD_ENGINE_VERSION;

use crate::forms::FinishedForm;
use crate::plan::{FinalProof, PLAN_VERSION, Plan, PlanStatus, StopReason, Summary, TOOL_VERSION};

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

/// Sequence one finished form.
pub fn plan(form: &FinishedForm, limits: &Limits, clock: &dyn Clock) -> Plan {
    let started = clock.now_ms();
    let _ = limits;
    let counts = form.state.crease_counts();
    let elapsed = (clock.now_ms() - started).max(0.0);
    Plan {
        version: PLAN_VERSION,
        tool_version: TOOL_VERSION.to_string(),
        engine_version: FOLD_ENGINE_VERSION,
        input_hash: form.input_hash.clone(),
        order: form.choice.clone(),
        status: PlanStatus::Failed,
        steps: Vec::new(),
        summary: Summary {
            folded_creases: counts.mountain + counts.valley,
            by_moves: 0,
            by_bases: 0,
            by_collapse: 0,
            final_proof: FinalProof::NotRun,
            time_ms: elapsed as u64,
            states_searched: 0,
            stop_reason: StopReason::NotImplemented,
        },
        refusal: None,
    }
}
