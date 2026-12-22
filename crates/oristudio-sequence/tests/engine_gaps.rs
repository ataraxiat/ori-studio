//! Moves the engine refuses that the paper can make (spec 10: a minimal
//! failing test, reported, not worked around in the engine). Ignored so the
//! crate's suite stays green; run with `--ignored` to see each still fail.

use std::time::Duration;

use oristudio_fold::{Direction, Extent, Placement, Seed};
use oristudio_sequence::fold_input::read_fold;
use oristudio_sequence::forms::FormSet;
use oristudio_sequence::plan::{Plan, StepKind};
use oristudio_sequence::plan_op::{Facing, PlanOp, Through};
use oristudio_sequence::sequencer::{Limits, plan, reprove};

mod support;

/// A whole-line precrease on the blank sheet along `line`.
fn precrease(line: Through, facing: Facing) -> PlanOp {
    PlanOp::Precrease {
        line,
        toward: [0.0, 0.0],
        direction: Direction::Valley,
        seed: Seed::All,
        extent: Extent::Whole,
        facing,
    }
}

/// A plain fold tucked over or under one face (`Placement::Over` or
/// `Under`) lands on the kabuto, but once a flat crease on the flat sheet
/// splits that face, the engine refuses the same fold with `layer_order`. A
/// flat crease does not change which paper can move where, so the paper can
/// still make the fold; the engine reads the tuck's target face alone
/// (`oristudio-fold/src/fold/closure.rs`, "the face it names read alone"),
/// where the compound tuck reads its target as a layer.
#[test]
#[ignore = "engine gap, reported: a tuck against a face a flat crease splits is refused"]
fn a_tuck_lands_after_a_flat_crease_splits_its_target() {
    let limits = Limits {
        max_states: 200,
        time_budget: Duration::from_secs(1_000_000),
    };
    let set = FormSet::enumerate(
        &read_fold(&support::kabuto_fixture()).unwrap_or_else(|e| panic!("{e}")),
        16,
        &Default::default(),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let lines: Vec<Through> = (0..9)
        .map(|k| Through {
            a: [0.0, k as f64 / 8.0],
            b: [1.0, 1.0 - k as f64 / 8.0],
        })
        .chain((1..8).map(|k| Through {
            a: [k as f64 / 8.0, 0.0],
            b: [k as f64 / 8.0, 1.0],
        }))
        .collect();
    let mut refused = Vec::new();
    for order in 0..set.len() {
        let form = set.form(order).unwrap_or_else(|e| panic!("{e}"));
        let planned: Plan = plan(&form, &limits, &support::StepClock::new());
        let tucks = planned.steps.iter().any(|s| {
            matches!(s.kind(), StepKind::Move { .. } | StepKind::Repeat { .. })
                && matches!(
                    s.op(),
                    PlanOp::Fold {
                        placement: Placement::Over { .. } | Placement::Under { .. },
                        ..
                    }
                )
        });
        if !tucks {
            continue;
        }
        reprove(&planned, &form).unwrap_or_else(|e| panic!("order {order}: {e}"));
        let facing = Facing {
            at: [0.5, 0.5],
            front: true,
        };
        for line in &lines {
            let mut value = serde_json::to_value(&planned).unwrap_or_else(|e| panic!("{e}"));
            let step = serde_json::json!({
                "kind": "precrease",
                "exact": true,
                "proof": "replayed",
                "op": precrease(*line, facing),
                "locating": {"by": "existing", "part": {"kind": "edge", "side": null, "segment": [[0.0, 0.0], [1.0, 0.0]]}},
                "before": value["steps"][0]["before"].clone(),
                "after": value["steps"][0]["before"].clone(),
                "creases": [],
                "references": [],
            });
            if let Some(steps) = value["steps"].as_array_mut() {
                steps.insert(0, step);
            }
            let Ok(with_line) = serde_json::from_value::<Plan>(value) else {
                continue;
            };
            if let Err(failure) = reprove(&with_line, &form)
                && failure.to_string().contains("layer_order")
                && with_line.steps.get(failure.step()).is_some_and(|s| {
                    matches!(
                        s.op(),
                        PlanOp::Fold {
                            placement: Placement::Over { .. } | Placement::Under { .. },
                            ..
                        }
                    )
                })
            {
                refused.push(format!("order {order}, line {line:?}: {failure}"));
            }
        }
    }
    assert!(
        refused.is_empty(),
        "the engine refuses tucks the paper can make:\n{}",
        refused.join("\n")
    );
}
