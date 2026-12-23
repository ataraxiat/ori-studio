//! Running the sequencer over patterns and recording what happened.
//!
//! Everything here is pure: text in, a report and the finished forms out. The
//! caller reads the files, supplies the clock and writes the pictures.

use oristudio_fold::{
    CompletionLimits, CreasePatternInput, ImportKind, ImportSegment, ImportSpace, ImportTarget,
    ImportedPattern, Letter, StartSide, State,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::fold_input::{AssignmentCounts, FoldPattern, read_fold};
use crate::forms::{DEFAULT_ORDERS, FinishedForm, FormSet, OrderCount, Refusal};
use crate::plan::{Plan, PlanStatus};
use crate::sequencer::{Clock, Limits, sequence};

/// How far the harness looks for an order it knows by its state.
pub const AUTHORED_SEARCH_CAP: usize = 100_000;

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
    /// The authored order's index in the import that reads `F` as hinted
    /// flat creases, when the pattern was authored in the Fold workspace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authored_order: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub version: u32,
    pub tool_version: String,
    pub engine_version: u32,
    /// Whether the build searched for named moves (`move-search`). Reports
    /// from before the feature always did.
    #[serde(default = "searched_moves")]
    pub move_search: bool,
    pub set: String,
    pub orders_requested: usize,
    pub max_states: u64,
    pub time_limit_ms: u64,
    pub patterns: Vec<PatternReport>,
}

fn searched_moves() -> bool {
    true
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
    /// The position (into `orders`) of the best plan, if any order did not
    /// fail.
    pub best: Option<usize>,
    /// Why the authored order is not among `orders`, when the pattern has
    /// one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authored_missing: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrderReport {
    pub index: usize,
    pub choice: Vec<usize>,
    /// This is the order the engine produced while authoring the pattern.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub authored: bool,
    pub plan: Plan,
}

/// The report and the states behind it, `forms[i]` and `stops[i]` for
/// `orders[i]`.
pub struct PatternRun {
    pub report: PatternReport,
    pub forms: Vec<Option<FinishedForm>>,
    /// The state each order's search stopped at, short of a flat sheet or a
    /// known base.
    pub stops: Vec<Option<State>>,
}

impl PatternRun {
    fn without_forms(meta: PatternMeta, outcome: PatternOutcome) -> PatternRun {
        PatternRun {
            report: PatternReport { meta, outcome },
            forms: Vec::new(),
            stops: Vec::new(),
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
        Ok(pattern) => {
            let authored = meta
                .authored_order
                .map(|index| authored_state(text, index, config));
            run_pattern(meta, &pattern, authored, config, clock)
        }
        Err(error) => PatternRun::without_forms(
            meta,
            PatternOutcome::Refused {
                refusal: Refusal::read(&error),
                assignments: error.counts(),
            },
        ),
    }
}

/// Run one pattern. `authored` is the state the engine produced while
/// authoring it, or why that could not be read; its order is tried as well,
/// found among the pattern's orders by its form.
pub fn run_pattern(
    meta: PatternMeta,
    pattern: &FoldPattern,
    authored: Option<Result<State, String>>,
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

    let mut tried: Vec<(usize, Result<FinishedForm, Refusal>)> =
        (0..set.len()).map(|i| (i, set.form(i))).collect();
    let mut authored_index = None;
    let mut authored_missing = None;
    match authored {
        None => {}
        Some(Err(why)) => authored_missing = Some(why),
        Some(Ok(target)) => match set
            .find(&target, AUTHORED_SEARCH_CAP)
            .and_then(|form| Some((form.index?, form)))
        {
            Some((index, form)) => {
                authored_index = Some(index);
                if index >= set.len() {
                    tried.push((index, Ok(form)));
                }
            }
            None => {
                authored_missing = Some(format!(
                    "no order among the first {AUTHORED_SEARCH_CAP} is the authored state's form"
                ))
            }
        },
    }

    let mut orders = Vec::with_capacity(tried.len());
    let mut forms = Vec::with_capacity(tried.len());
    let mut stops = Vec::with_capacity(tried.len());
    for (index, form) in tried {
        let (choice, planned) = match form {
            Ok(form) => {
                let sequenced = sequence(&form, &config.limits, clock);
                let entry = (form.choice.clone(), sequenced.plan);
                forms.push(Some(form));
                stops.push(sequenced.stopped_at);
                entry
            }
            Err(refusal) => {
                forms.push(None);
                stops.push(None);
                (
                    set.choices()[index].clone(),
                    Plan::refused(pattern.hash.clone(), refusal, 0),
                )
            }
        };
        orders.push(OrderReport {
            index,
            choice,
            authored: authored_index == Some(index),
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
                authored_missing,
            })),
        },
        forms,
        stops,
    }
}

/// The state the engine produced while authoring a pattern: the FOLD text
/// imported with each `F` a flat crease remembering its hinted letter
/// (`oristudio:edges_fold_direction_hint`, 1 for a mountain), at its
/// `index`-th order.
pub fn authored_state(text: &str, index: usize, config: &RunConfig) -> Result<State, String> {
    let fold: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let read = |name: &str| -> Result<&Vec<Value>, String> {
        fold.get(name)
            .and_then(Value::as_array)
            .ok_or_else(|| format!("the file has no `{name}`"))
    };
    let coords = read("vertices_coords")?;
    let edges = read("edges_vertices")?;
    let assignments = read("edges_assignment")?;
    let hints = read("oristudio:edges_fold_direction_hint")?;
    let point = |i: &Value| -> Option<[f64; 2]> {
        let p = coords.get(usize::try_from(i.as_u64()?).ok()?)?.as_array()?;
        Some([p.first()?.as_f64()?, p.get(1)?.as_f64()?])
    };
    let mut segments = Vec::with_capacity(edges.len());
    for (k, edge) in edges.iter().enumerate() {
        let ends = edge.as_array().ok_or("an edge is not a pair")?;
        let (Some(from), Some(to)) = (ends.first().and_then(point), ends.get(1).and_then(point))
        else {
            return Err(format!("edge {k} has no vertices"));
        };
        let hint = hints.get(k).and_then(Value::as_u64);
        let kind = match assignments.get(k).and_then(Value::as_str) {
            Some("B") => ImportKind::Border,
            Some("M") => ImportKind::Mountain,
            Some("V") => ImportKind::Valley,
            Some("F") => ImportKind::Unassigned {
                hint: Some(if hint == Some(1) {
                    Letter::Mountain
                } else {
                    Letter::Valley
                }),
            },
            other => return Err(format!("edge {k} has the assignment {other:?}")),
        };
        segments.push(ImportSegment { from, to, kind });
    }
    let input = CreasePatternInput {
        space: ImportSpace::Sheet,
        segments,
    };
    let pattern = ImportedPattern::new(
        &input,
        ImportTarget::Empty {
            start: StartSide::Front,
        },
    )
    .map_err(|e| e.to_string())?;
    let completions = pattern
        .complete(&config.completion)
        .map_err(|e| e.to_string())?;
    let (picks, _) = completions.picks(index + 1);
    let order = picks
        .get(index)
        .and_then(|pick| completions.order(pick))
        .ok_or_else(|| format!("the hinted import has no order {index}"))?;
    pattern.state(order).map_err(|e| e.to_string())
}

fn elapsed_ms(clock: &dyn Clock, since: f64) -> u64 {
    (clock.now_ms() - since).max(0.0) as u64
}

/// The fewest folded creases left to a guided collapse (those explained by
/// proven named moves or a known base's stored sequence, both step by step),
/// then the fewest steps. Spec 6.2 counted named moves only; the owner chose
/// step-by-step instructions over it (plan rows 47 and 48). A failed plan is
/// never the best; the lowest index wins a tie.
pub fn best_order(orders: &[OrderReport]) -> Option<usize> {
    orders
        .iter()
        .enumerate()
        .filter(|(_, o)| o.plan.status != PlanStatus::Failed)
        .min_by_key(|(_, o)| {
            (
                std::cmp::Reverse(o.plan.summary.by_moves + o.plan.summary.by_bases),
                o.plan.steps.len(),
                o.index,
            )
        })
        .map(|(position, _)| position)
}
