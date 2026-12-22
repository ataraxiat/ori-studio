//! Running the sequencer over patterns and recording what happened.
//!
//! Everything here is pure: text in, a report and the finished forms out. The
//! caller reads the files, supplies the clock and writes the pictures.

use oristudio_fold::CompletionLimits;
use serde::{Deserialize, Serialize};

use crate::fold_input::{AssignmentCounts, FoldPattern, read_fold};
use crate::forms::{DEFAULT_ORDERS, FinishedForm, FormSet, OrderCount, Refusal};
use crate::plan::{Plan, PlanStatus};
use crate::sequencer::{Clock, Limits, plan};

pub const REPORT_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy)]
pub struct RunConfig {
    /// Layer orders tried per pattern.
    pub orders: usize,
    pub limits: Limits,
    pub completion: CompletionLimits,
}

impl Default for RunConfig {
    fn default() -> RunConfig {
        RunConfig {
            orders: DEFAULT_ORDERS,
            limits: Limits::default(),
            completion: CompletionLimits::default(),
        }
    }
}

/// What a pattern is called and where it came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatternMeta {
    pub name: String,
    pub source: String,
    /// Valid layer orders Flat-Folder published.
    pub published_orders: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub version: u32,
    pub tool_version: String,
    pub engine_version: u32,
    pub set: String,
    pub orders_requested: usize,
    pub max_states: u64,
    pub time_limit_ms: u64,
    pub patterns: Vec<PatternReport>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PatternReport {
    #[serde(flatten)]
    pub meta: PatternMeta,
    pub outcome: PatternOutcome,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum PatternOutcome {
    /// The pattern was not found (a missing fixture, a corpus file).
    Missing {
        reason: String,
    },
    /// The file could not be read, or the engine refused to give it a
    /// finished form.
    Refused {
        refusal: Refusal,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        assignments: Option<AssignmentCounts>,
    },
    Sequenced(Box<Sequenced>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sequenced {
    pub assignments: AssignmentCounts,
    pub input_hash: String,
    pub count: OrderCount,
    /// The enumeration found more orders than the ones tried.
    pub more_orders: bool,
    pub forms_ms: u64,
    pub orders: Vec<OrderReport>,
    /// The index (into `orders`) of the best plan, if any order did not fail.
    pub best: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrderReport {
    pub index: usize,
    pub choice: Vec<usize>,
    pub plan: Plan,
}

/// The report and the states behind it, `forms[i]` for `orders[i]`.
pub struct PatternRun {
    pub report: PatternReport,
    pub forms: Vec<Option<FinishedForm>>,
}

impl PatternRun {
    fn without_forms(meta: PatternMeta, outcome: PatternOutcome) -> PatternRun {
        PatternRun {
            report: PatternReport { meta, outcome },
            forms: Vec::new(),
        }
    }

    pub fn missing(meta: PatternMeta, reason: impl Into<String>) -> PatternRun {
        PatternRun::without_forms(
            meta,
            PatternOutcome::Missing {
                reason: reason.into(),
            },
        )
    }
}

/// Run one pattern from its FOLD text.
pub fn run_text(
    meta: PatternMeta,
    text: &str,
    config: &RunConfig,
    clock: &dyn Clock,
) -> PatternRun {
    match read_fold(text) {
        Ok(pattern) => run_pattern(meta, &pattern, config, clock),
        Err(error) => PatternRun::without_forms(
            meta,
            PatternOutcome::Refused {
                refusal: Refusal::read(&error),
                assignments: error.counts(),
            },
        ),
    }
}

pub fn run_pattern(
    meta: PatternMeta,
    pattern: &FoldPattern,
    config: &RunConfig,
    clock: &dyn Clock,
) -> PatternRun {
    let started = clock.now_ms();
    let set = match FormSet::enumerate(pattern, config.orders, &config.completion) {
        Ok(set) => set,
        Err(refusal) => {
            return PatternRun::without_forms(
                meta,
                PatternOutcome::Refused {
                    refusal,
                    assignments: Some(pattern.counts),
                },
            );
        }
    };
    let forms_ms = elapsed_ms(clock, started);

    let mut orders = Vec::with_capacity(set.len());
    let mut forms = Vec::with_capacity(set.len());
    for index in 0..set.len() {
        let planned = match set.form(index) {
            Ok(form) => {
                let planned = plan(&form, &config.limits, clock);
                forms.push(Some(form));
                planned
            }
            Err(refusal) => {
                forms.push(None);
                Plan::refused(pattern.hash.clone(), refusal, 0)
            }
        };
        orders.push(OrderReport {
            index,
            choice: set.choices()[index].clone(),
            plan: planned,
        });
    }
    let best = best_order(&orders);
    PatternRun {
        report: PatternReport {
            meta,
            outcome: PatternOutcome::Sequenced(Box::new(Sequenced {
                assignments: pattern.counts,
                input_hash: pattern.hash.clone(),
                count: set.count(),
                more_orders: set.more(),
                forms_ms,
                orders,
                best,
            })),
        },
        forms,
    }
}

fn elapsed_ms(clock: &dyn Clock, since: f64) -> u64 {
    (clock.now_ms() - since).max(0.0) as u64
}

/// Spec 6.2: the most folded creases explained by proven named moves, then
/// the fewest steps. A failed plan is never the best; the lowest index wins a
/// tie.
pub fn best_order(orders: &[OrderReport]) -> Option<usize> {
    orders
        .iter()
        .filter(|o| o.plan.status != PlanStatus::Failed)
        .min_by_key(|o| {
            (
                std::cmp::Reverse(o.plan.summary.by_moves),
                o.plan.steps.len(),
                o.index,
            )
        })
        .map(|o| o.index)
}
