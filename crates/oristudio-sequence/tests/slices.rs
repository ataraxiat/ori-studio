//! The search in slices (`implementation-plans/make-instructions.md`,
//! section 2): the app runs it a few milliseconds at a time so a worker can
//! read Stop, and Stop keeps what the search found.
// Most of these tests need the move search; its helpers go unused without it.
#![cfg_attr(not(feature = "move-search"), allow(unused))]

use std::time::Duration;

use oristudio_sequence::fold_input::read_fold;
use oristudio_sequence::forms::{FinishedForm, FormSet};
use oristudio_sequence::plan::{FinalProof, Plan, PlanStatus, StopReason};
use oristudio_sequence::search::Search;
use oristudio_sequence::sequencer::{Clock, Limits, complete, known_bases, plan, reprove};

mod support;

/// A state limit that ends the search, and no time limit a test could hit.
const LIMITS: Limits = Limits {
    max_states: 200,
    time_budget: Duration::from_secs(1_000_000),
};

const SLICE_MS: f64 = 5.0;

fn forms(text: &str) -> FormSet {
    let pattern = read_fold(text).unwrap_or_else(|e| panic!("{e}"));
    FormSet::enumerate(&pattern, 16, &Default::default()).unwrap_or_else(|e| panic!("{e}"))
}

fn frog_lily() -> String {
    let path = support::repo_root().join("tests/fixtures/cp-instructions/frog-lily.fold");
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn text(mut plan: Plan) -> String {
    // The time counts clock reads, which slicing adds.
    plan.summary.time_ms = 0;
    serde_json::to_string(&plan).unwrap_or_else(|e| panic!("{e}"))
}

/// The search in `SLICE_MS` slices until it is over, or until `stop_after`
/// slices when given, then the plan: what the app's session does.
fn sliced(form: &FinishedForm, limits: &Limits, stop_after: Option<usize>) -> (Plan, usize) {
    let clock = support::StepClock::new();
    let started = clock.now_ms();
    let mut search = Search::start(
        &form.state,
        &form.flat_lines,
        known_bases().as_ref().ok(),
        &clock,
    );
    let mut slices = 0;
    loop {
        if stop_after == Some(slices) {
            search.stop();
        }
        slices += 1;
        let until = clock.now_ms() + SLICE_MS;
        if search.advance(limits, &clock, until).is_some() {
            break;
        }
    }
    (
        complete(form, search.finish(), started, &clock).plan,
        slices,
    )
}

#[cfg(feature = "move-search")]
#[test]
fn a_search_in_slices_plans_what_one_call_plans() {
    let kabuto = forms(&support::kabuto_fixture());
    let mut cases: Vec<(String, FinishedForm, Limits)> = (0..kabuto.len())
        .map(|i| {
            let form = kabuto.form(i).unwrap_or_else(|e| panic!("{e}"));
            (format!("kabuto order {i}"), form, LIMITS)
        })
        .collect();
    let lily = forms(&frog_lily());
    cases.push((
        "frog-lily order 0".to_string(),
        lily.form(0).unwrap_or_else(|e| panic!("{e}")),
        Limits {
            max_states: 40,
            ..LIMITS
        },
    ));
    for (name, form, limits) in &cases {
        let whole = plan(form, limits, &support::StepClock::new());
        let (parts, slices) = sliced(form, limits, None);
        eprintln!(
            "{name}: {} slices, {} states, stop {}",
            slices,
            whole.summary.states_searched,
            whole.summary.stop_reason.as_str()
        );
        assert!(slices > 1, "{name}: the search ran in one slice");
        assert!(
            matches!(
                whole.summary.stop_reason,
                StopReason::Complete | StopReason::StateLimit
            ),
            "{name}: {}",
            whole.summary.stop_reason.as_str()
        );
        assert_eq!(text(parts), text(whole), "{name}");
    }
}

#[cfg(feature = "move-search")]
#[test]
fn stop_plans_from_what_the_search_found() {
    let form = forms(&support::kabuto_fixture())
        .form(0)
        .unwrap_or_else(|e| panic!("{e}"));
    let (plan, slices) = sliced(&form, &LIMITS, Some(1));
    eprintln!(
        "stopped after {slices} slices: {} in {} steps, {} states",
        plan.status.as_str(),
        plan.steps.len(),
        plan.summary.states_searched
    );
    assert_eq!(plan.summary.stop_reason, StopReason::Stopped);
    assert_eq!(plan.summary.final_proof, FinalProof::Passed);
    assert!(plan.summary.states_searched > 0);
    assert!(plan.summary.states_searched < LIMITS.max_states);
    reprove(&plan, &form).unwrap_or_else(|e| panic!("{e}"));
    let json = serde_json::to_value(&plan).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(json["summary"]["stop_reason"], "stopped");
}

#[test]
fn a_search_stopped_before_it_starts_plans_from_the_finished_form() {
    let form = forms(&support::kabuto_fixture())
        .form(0)
        .unwrap_or_else(|e| panic!("{e}"));
    let (plan, _) = sliced(&form, &LIMITS, Some(0));
    assert_eq!(plan.summary.stop_reason, StopReason::Stopped);
    assert_eq!(plan.summary.states_searched, 0);
    assert_eq!(plan.status, PlanStatus::CollapseOnly);
    assert_eq!(plan.summary.final_proof, FinalProof::Passed);
}

/// Spec 8.4: a build without the move search plans by a known base or a
/// guided collapse, and names no move.
#[cfg(not(feature = "move-search"))]
#[test]
fn without_the_move_search_kabuto_is_a_collapse_or_a_base() {
    use oristudio_sequence::plan::StepKind;

    let set = forms(&support::kabuto_fixture());
    for order in 0..set.len() {
        let form = set.form(order).unwrap_or_else(|e| panic!("{e}"));
        let plan = plan(&form, &LIMITS, &support::StepClock::new());
        eprintln!(
            "kabuto order {order}: {} in {} steps",
            plan.status.as_str(),
            plan.steps.len()
        );
        let by_base = plan.status == PlanStatus::MoveByMove && plan.bases().count() > 0;
        assert!(
            plan.status == PlanStatus::CollapseOnly || by_base,
            "order {order}: {}",
            plan.status.as_str()
        );
        assert!(
            plan.steps
                .iter()
                .all(|s| !matches!(s.kind(), StepKind::Move { .. } | StepKind::Repeat { .. })),
            "order {order}: a step is a named move"
        );
        assert_eq!(plan.summary.by_moves, 0);
        assert_eq!(plan.summary.final_proof, FinalProof::Passed);
        reprove(&plan, &form).unwrap_or_else(|e| panic!("order {order}: {e}"));
    }
}

#[test]
fn the_build_says_whether_it_has_the_move_search() {
    assert_eq!(
        oristudio_sequence::plan::MOVE_SEARCH,
        cfg!(feature = "move-search")
    );
}
