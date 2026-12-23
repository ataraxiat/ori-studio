//! The sequencer end to end (spec 6.2 to 6.7, and the never-lie tests of
//! spec 9): what `plan` returns for a finished form, and what a plan
//! document must fail when it is corrupted.
// Most of these tests need the move search; its helpers go unused without it.
#![cfg_attr(not(feature = "move-search"), allow(unused))]

use std::time::Duration;

use oristudio_sequence::creasing::{check_instruction, check_label};
use oristudio_sequence::fold_input::read_fold;
use oristudio_sequence::forms::{FinishedForm, FormSet};
use oristudio_sequence::plan::{FinalProof, Plan, PlanStatus, Proof, StepKind, StopReason};
use oristudio_sequence::sequencer::{Limits, plan, reprove};
use serde_json::{Value, json};

mod support;

/// A state limit and no time limit a test could hit: the clock never decides.
const LIMITS: Limits = Limits {
    max_states: 200,
    time_budget: Duration::from_secs(1_000_000),
};

fn forms(text: &str) -> FormSet {
    let pattern = read_fold(text).unwrap_or_else(|e| panic!("{e}"));
    FormSet::enumerate(&pattern, 16, &Default::default()).unwrap_or_else(|e| panic!("{e}"))
}

fn kabuto(order: usize) -> FinishedForm {
    forms(&support::kabuto_fixture())
        .form(order)
        .unwrap_or_else(|e| panic!("{e}"))
}

fn planned(form: &FinishedForm, limits: &Limits) -> Plan {
    plan(form, limits, &support::StepClock::new())
}

fn move_count(plan: &Plan) -> usize {
    plan.steps
        .iter()
        .filter(|s| matches!(s.kind(), StepKind::Move { .. } | StepKind::Repeat { .. }))
        .count()
}

#[cfg(feature = "move-search")]
#[test]
fn every_kabuto_order_is_planned_move_by_move_and_its_plan_replays() {
    let set = forms(&support::kabuto_fixture());
    assert_eq!(set.len(), 9);
    for order in 0..set.len() {
        let form = set.form(order).unwrap_or_else(|e| panic!("{e}"));
        let plan = planned(&form, &LIMITS);
        eprintln!(
            "kabuto order {order}: {} in {} steps, {} moves, {} by moves, stop {}",
            plan.status.as_str(),
            plan.steps.len(),
            move_count(&plan),
            plan.summary.by_moves,
            plan.summary.stop_reason.as_str()
        );
        assert_eq!(plan.status, PlanStatus::MoveByMove, "order {order}");
        assert_eq!(plan.summary.final_proof, FinalProof::Passed);
        assert_eq!(plan.summary.by_moves, 20);
        assert_eq!(plan.summary.stop_reason, StopReason::Complete);
        reprove(&plan, &form).unwrap_or_else(|e| panic!("order {order}: {e}"));
        let text = serde_json::to_string(&plan).unwrap_or_else(|e| panic!("{e}"));
        let read: Plan = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}"));
        reprove(&read, &form).unwrap_or_else(|e| panic!("order {order}, read back: {e}"));
    }
}

/// The start the search ranks first can fail to assemble. The plan then
/// falls back to the finished form's own collapse, the plan the build
/// without the move search makes, rather than to no plan.
#[test]
fn a_start_that_does_not_assemble_falls_back_to_the_finished_forms_collapse() {
    use oristudio_fold::{Direction, PlainFold, Side, StartSide, State};
    use oristudio_geometry::Line;
    use oristudio_sequence::search::{Node, SearchResult, Searched};
    use oristudio_sequence::sequencer::complete;

    let form = kabuto(0);
    let outline = form.state.sheet().outline();
    let diagonal = Line::from_points(outline[0], outline[2]).unwrap_or_else(|| panic!("no line"));
    let halved = State::flat(form.state.sheet().clone(), StartSide::Front)
        .unwrap_or_else(|e| panic!("{e}"))
        .fold(&PlainFold::new(diagonal, Side::Positive, Direction::Valley))
        .unwrap_or_else(|e| panic!("{e}"))
        .state;
    let node = |state: State, moves, folded| Node {
        state,
        link: None,
        moves,
        folded,
        base: None,
        searched: Searched::NotYet,
    };
    let counts = form.state.crease_counts();
    let searched = SearchResult {
        nodes: vec![
            node(form.state.clone(), 0, counts.mountain + counts.valley),
            node(halved, 1, 1),
        ],
        stop_reason: StopReason::Exhausted,
        states: 2,
    };
    let plan = complete(&form, searched, 0.0, &support::StepClock::new()).plan;
    assert_eq!(plan.status, PlanStatus::CollapseOnly, "{:?}", plan.failure);
    assert_eq!(plan.summary.final_proof, FinalProof::Passed);
}

/// An edit to a plan's JSON.
type Corruption = Box<dyn Fn(&mut Value)>;

/// Spec 9: a corrupted step must fail the proof.
#[cfg(feature = "move-search")]
#[test]
fn a_corrupted_step_fails_the_final_proof() {
    let form = kabuto(0);
    let plan = planned(&form, &LIMITS);
    assert_eq!(plan.summary.final_proof, FinalProof::Passed);
    let value = serde_json::to_value(&plan).unwrap_or_else(|e| panic!("{e}"));
    let moves: Vec<usize> = plan
        .steps
        .iter()
        .enumerate()
        .filter(|(_, s)| matches!(s.kind(), StepKind::Move { .. }))
        .map(|(i, _)| i)
        .collect();
    let (first, last) = (moves[0], moves[moves.len() - 1]);
    let corruptions: Vec<(&str, Corruption)> = vec![
        (
            "moved line",
            Box::new(move |v: &mut Value| {
                let a = &mut v["steps"][last]["op"]["line"]["a"][0];
                *a = json!(a.as_f64().unwrap_or(0.0) + 0.01);
            }),
        ),
        (
            "flipped direction",
            Box::new(move |v: &mut Value| {
                let step = &mut v["steps"][last];
                let flipped = if step["op"]["direction"] == "valley" {
                    "mountain"
                } else {
                    "valley"
                };
                step["op"]["direction"] = json!(flipped);
                step["family"] = json!(flipped);
            }),
        ),
        (
            "dropped move",
            Box::new(move |v: &mut Value| {
                if let Some(steps) = v["steps"].as_array_mut() {
                    steps.remove(first);
                }
            }),
        ),
        (
            "dropped last move",
            Box::new(move |v: &mut Value| {
                if let Some(steps) = v["steps"].as_array_mut() {
                    steps.remove(last);
                }
            }),
        ),
    ];
    let mut mislabelled = value.clone();
    mislabelled["steps"][last]["op"]["direction"] =
        json!(if value["steps"][last]["op"]["direction"] == "valley" {
            "mountain"
        } else {
            "valley"
        });
    assert!(
        serde_json::from_value::<Plan>(mislabelled).is_err(),
        "a move whose operation is not its family does not read"
    );
    for (name, corrupt) in corruptions {
        let mut bad = value.clone();
        corrupt(&mut bad);
        let bad: Plan = serde_json::from_value(bad).unwrap_or_else(|e| panic!("{name}: {e}"));
        let failure = reprove(&bad, &form).expect_err(name);
        eprintln!("{name}: fails at step {}: {failure}", failure.step());
    }
}

/// Spec 9 and R5: a collapse never counts as a named move.
#[cfg(feature = "move-search")]
#[test]
fn a_collapse_never_counts_as_a_named_move() {
    let form = kabuto(0);
    let none = Limits {
        max_states: 0,
        ..LIMITS
    };
    let plan = planned(&form, &none);
    assert_eq!(plan.status, PlanStatus::CollapseOnly);
    assert_eq!(plan.summary.stop_reason, StopReason::StateLimit);
    assert_eq!(plan.summary.final_proof, FinalProof::Passed);
    assert_eq!(plan.summary.by_moves, 0);
    assert_eq!(plan.summary.by_collapse, plan.summary.folded_creases);
    assert_eq!(plan.moves().count(), 0);
    let collapses: Vec<_> = plan
        .steps
        .iter()
        .filter(|s| matches!(s.kind(), StepKind::GuidedCollapse { .. }))
        .collect();
    assert_eq!(collapses.len(), 1);
    assert_eq!(collapses[0].proof(), Proof::Guidance);
    assert_eq!(collapses[0].op().family(), None);
    assert!(
        plan.stop.is_some(),
        "a collapse names where the search stopped"
    );
    reprove(&plan, &form).unwrap_or_else(|e| panic!("{e}"));

    let found = planned(&form, &LIMITS);
    assert!(
        found.summary.by_moves > plan.summary.by_moves,
        "moves the search proves count, the collapse's creases do not"
    );
}

/// Spec 6.4: the collapse step carries the working order, in either build.
#[test]
fn the_collapse_step_carries_its_working_order() {
    let form = kabuto(0);
    let none = Limits {
        max_states: 0,
        ..LIMITS
    };
    let plan = planned(&form, &none);
    assert_eq!(plan.status, PlanStatus::CollapseOnly);
    let collapse = plan
        .steps
        .iter()
        .find(|s| matches!(s.kind(), StepKind::GuidedCollapse { .. }))
        .unwrap_or_else(|| panic!("no collapse step"));
    let StepKind::GuidedCollapse { order: Some(order) } = collapse.kind() else {
        panic!("the collapse step has no working order");
    };
    assert_eq!(order.note, oristudio_sequence::guided::SUGGESTED_ORDER);
    assert_eq!(order.areas[0].vertex, [0.5, 0.5]);
    let listed: usize = order.areas.iter().map(|a| a.creases.len()).sum();
    assert_eq!(
        listed, plan.summary.by_collapse,
        "every collapse crease once"
    );
    assert!(order.areas.iter().any(|a| a.mirror.is_some()));
    let text = serde_json::to_string(&plan).unwrap_or_else(|e| panic!("{e}"));
    let read: Plan = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(read, plan);
    reprove(&read, &form).unwrap_or_else(|e| panic!("{e}"));
}

/// Spec 9: a judgement fold keeps its label through the plan's JSON.
#[cfg(feature = "move-search")]
#[test]
fn a_judgement_fold_keeps_its_label_in_the_plan_json() {
    let (s, c) = 17f64.to_radians().sin_cos();
    let t = s / c * 0.5;
    let text = support::square_with(&[([0.0, 0.5 - t], [1.0, 0.5 + t], "V")]);
    let set = forms(&text);
    let form = set.form(0).unwrap_or_else(|e| panic!("{e}"));
    let plan = planned(&form, &LIMITS);
    assert_eq!(plan.status, PlanStatus::MoveByMove);
    assert_eq!(plan.summary.final_proof, FinalProof::Passed);
    let json = serde_json::to_value(&plan).unwrap_or_else(|e| panic!("{e}"));
    let labelled: Vec<&Value> = json["steps"]
        .as_array()
        .unwrap_or_else(|| panic!("steps"))
        .iter()
        .filter(|s| s.get("label").is_some())
        .collect();
    eprintln!(
        "labelled steps: {}",
        serde_json::to_string_pretty(&labelled).unwrap_or_default()
    );
    let precrease = labelled
        .iter()
        .find(|s| s["kind"] == "precrease")
        .unwrap_or_else(|| panic!("the awkward line is precreased by judgement"));
    assert_eq!(precrease["exact"], false);
    assert_eq!(precrease["proof"], "judgement");
    let label = precrease["label"].as_str().unwrap_or_default();
    assert!(
        label == "By eye" || label.starts_with("Approximate"),
        "{label}"
    );
    let read: Plan = serde_json::from_value(json.clone()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(read, plan);
    let mut stripped = json.clone();
    if let Some(steps) = stripped["steps"].as_array_mut() {
        for step in steps {
            if let Some(object) = step.as_object_mut() {
                object.remove("label");
            }
        }
    }
    assert!(
        serde_json::from_value::<Plan>(stripped).is_err(),
        "a judgement step read without its label is refused"
    );
    reprove(&read, &form).unwrap_or_else(|e| panic!("{e}"));
}

/// Spec 9: no measurement words reach any step's text.
#[test]
fn no_step_text_measures() {
    let set = forms(&support::kabuto_fixture());
    let mut plans: Vec<Plan> = (0..set.len())
        .map(|i| planned(&set.form(i).unwrap_or_else(|e| panic!("{e}")), &LIMITS))
        .collect();
    let (s, c) = 17f64.to_radians().sin_cos();
    let t = s / c * 0.5;
    let awkward = forms(&support::square_with(&[(
        [0.0, 0.5 - t],
        [1.0, 0.5 + t],
        "V",
    )]));
    plans.push(planned(
        &awkward.form(0).unwrap_or_else(|e| panic!("{e}")),
        &LIMITS,
    ));
    let mut checked = 0;
    for plan in &plans {
        for (i, step) in plan.steps.iter().enumerate() {
            for sentence in step.sentences() {
                check_instruction(&sentence)
                    .unwrap_or_else(|e| panic!("step {i}: {sentence:?}: {e}"));
                checked += 1;
            }
            if let Some(label) = step.label() {
                check_label(&label).unwrap_or_else(|e| panic!("step {i}: {label:?}: {e}"));
                checked += 1;
            }
        }
        if let Some(creasing) = &plan.creasing {
            creasing.validate().unwrap_or_else(|e| panic!("{e}"));
        }
    }
    eprintln!("{checked} sentences and labels over {} plans", plans.len());
    assert!(checked > 0);
}

/// Spec 6.2: the same input and limits give the same plan, byte for byte
/// apart from its time.
#[test]
fn the_same_input_and_limits_give_the_same_plan() {
    for order in [0, 4] {
        let form = kabuto(order);
        let texts: Vec<String> = (0..2)
            .map(|_| {
                let mut plan = planned(&form, &LIMITS);
                plan.summary.time_ms = 0;
                serde_json::to_string(&plan).unwrap_or_else(|e| panic!("{e}"))
            })
            .collect();
        assert_eq!(texts[0], texts[1], "order {order}");
    }
}

/// Spec 6.2: the same move on mirror-image flaps is one search step and one
/// instruction with a repeat, each copy proven and replayed on its own.
#[cfg(feature = "move-search")]
#[test]
fn mirror_image_flaps_fold_as_a_move_and_its_repeat() {
    let text =
        support::square_with(&[([0.0, 0.5], [0.5, 0.0], "V"), ([0.5, 0.0], [1.0, 0.5], "V")]);
    let set = forms(&text);
    let form = set.form(0).unwrap_or_else(|e| panic!("{e}"));
    let plan = planned(&form, &LIMITS);
    let kinds: Vec<&StepKind> = plan.steps.iter().map(|s| s.kind()).collect();
    eprintln!("{kinds:?}");
    assert_eq!(plan.status, PlanStatus::MoveByMove);
    let first = plan
        .steps
        .iter()
        .position(|s| matches!(s.kind(), StepKind::Move { .. }))
        .unwrap_or_else(|| panic!("a move"));
    assert!(
        plan.steps.iter().any(|s| matches!(
            s.kind(),
            StepKind::Repeat { of, copies: 2 } if *of as usize == first
        )),
        "the second corner repeats the first"
    );
    assert_eq!(plan.moves().count(), 1);
    reprove(&plan, &form).unwrap_or_else(|e| panic!("{e}"));
}
