//! Moves the engine refused that the paper can make (spec 10: a minimal
//! failing test, reported, not worked around in the engine). A gap still
//! open is ignored so the crate's suite stays green (run with `--ignored` to
//! see it fail); a fixed one stays here as a regression test.
// The grid test needs the move search; its imports go unused without it.
#![cfg_attr(not(feature = "move-search"), allow(unused))]

use std::time::Duration;

use oristudio_fold::{Direction, Extent, Placement, Seed};
use oristudio_sequence::fold_input::read_fold;
use oristudio_sequence::forms::FormSet;
use oristudio_sequence::plan::{FinalProof, Plan, PlanStatus, StepKind};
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
/// `Under`) lands on the kabuto, and still lands once a flat crease on the
/// flat sheet splits that face: a flat crease does not change which paper can
/// move where. Fixed in the engine, which now reads the tuck's target as its
/// flat layer (`oristudio-fold/tests/tuck_flat_crease.rs`).
#[test]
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

/// The decision run's failure shape outside the held-out set: Flat-Folder's
/// `grids/047_brown_4x4_A25` (vendored as `brown_4x4_A25.fold`) collapses its
/// precreased sheet, then tucks four flaps under faces the collapse's unused
/// precreases split. The search proves each tuck on the uncreased model; the
/// final proof replays it after the precreases, where the engine refused the
/// first with `layer_order` until it read the tuck's target and the faces
/// above and below it as flat layers.
#[cfg(feature = "move-search")]
#[test]
fn a_collapsed_grid_tucks_under_faces_its_precreases_split() {
    let path = support::repo_root().join("tests/fixtures/flat-folder/brown_4x4_A25.fold");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let set = FormSet::enumerate(
        &read_fold(&text).unwrap_or_else(|e| panic!("{e}")),
        16,
        &Default::default(),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(set.len(), 1);
    let form = set.form(0).unwrap_or_else(|e| panic!("{e}"));
    let planned = plan(&form, &Limits::default(), &support::StepClock::new());
    assert_eq!(planned.failure, None);
    assert_eq!(planned.status, PlanStatus::CollapseThenMoves);
    assert_eq!(planned.summary.final_proof, FinalProof::Passed);
    let collapse = planned
        .steps
        .iter()
        .position(|s| matches!(s.op(), PlanOp::Collapse { .. }))
        .unwrap_or_else(|| panic!("the plan collapses"));
    assert!(
        planned.steps[..collapse]
            .iter()
            .any(|s| matches!(s.op(), PlanOp::Precrease { .. }))
    );
    let tucks = planned.steps[collapse..]
        .iter()
        .filter(|s| {
            matches!(
                s.op(),
                PlanOp::Fold {
                    placement: Placement::Under { .. },
                    ..
                }
            )
        })
        .count();
    assert_eq!(tucks, 4, "the four flaps are tucked after the collapse");
    reprove(&planned, &form).unwrap_or_else(|e| panic!("{e}"));
}
