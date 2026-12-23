//! The move-by-move gate (spec 8.3) and the guided-collapse gate (spec 8.4)
//! as `gate::check` and `gate::check_guided` apply them to one plan.

use oristudio_fold::StartSide;
use oristudio_sequence::corpus::Benchmark;
use oristudio_sequence::digest::StateRef;
use oristudio_sequence::gate::{TIME_LIMIT_MS, check, check_guided};
use oristudio_sequence::harness::{OrderReport, best_order};
use oristudio_sequence::plan::{
    FinalProof, KnownBase, MoveFamily, PLAN_VERSION, Plan, PlanStatus, Step, StepKind, StopReason,
    Summary,
};

fn state() -> StateRef {
    StateRef {
        digest: "ab".repeat(32),
        mountains: 1,
        valleys: 1,
        faces: 2,
    }
}

mod support;

fn step(kind: StepKind) -> Step {
    Step::new(
        kind.clone(),
        support::op_for(&kind),
        state(),
        state(),
        vec![],
        vec![],
        support::locating_for(&kind),
    )
    .unwrap_or_else(|e| panic!("{e}"))
}

fn base(base: KnownBase) -> Step {
    step(StepKind::Base { base })
}

fn named(family: MoveFamily) -> Step {
    step(StepKind::Move { family })
}

fn collapse() -> Step {
    step(StepKind::GuidedCollapse { order: None })
}

fn plan(status: PlanStatus, steps: Vec<Step>) -> Plan {
    Plan {
        version: PLAN_VERSION,
        tool_version: "0.0.0".to_string(),
        engine_version: 9,
        input_hash: "cd".repeat(32),
        order: vec![0],
        status,
        start: StartSide::Front,
        steps,
        creasing: None,
        flat_lines: Vec::new(),
        summary: Summary {
            folded_creases: 10,
            by_moves: 10,
            by_bases: 0,
            by_collapse: 0,
            final_proof: FinalProof::Passed,
            unresolved_creases: 0,
            time_ms: 1_000,
            states_searched: 10,
            stop_reason: StopReason::Complete,
        },
        stop: None,
        refusal: None,
        judgement_folds: Vec::new(),
        failure: None,
    }
}

#[test]
fn the_crane_passes_with_a_bird_base_and_named_reverse_folds() {
    let crane = plan(
        PlanStatus::MoveByMove,
        vec![
            base(KnownBase::Bird),
            named(MoveFamily::InsideReverse),
            named(MoveFamily::InsideReverse),
            named(MoveFamily::InsideReverse),
        ],
    );
    assert_eq!(check(Benchmark::Crane, &crane), Ok(()));
}

#[test]
fn the_crane_passes_with_named_petal_folds_outside_a_base() {
    let crane = plan(
        PlanStatus::MoveByMove,
        vec![
            named(MoveFamily::Petal),
            named(MoveFamily::Petal),
            named(MoveFamily::OutsideReverse),
        ],
    );
    assert_eq!(check(Benchmark::Crane, &crane), Ok(()));
}

#[test]
fn the_crane_fails_without_named_reverse_folds() {
    let crane = plan(
        PlanStatus::MoveByMove,
        vec![base(KnownBase::Bird), named(MoveFamily::Valley)],
    );
    assert!(check(Benchmark::Crane, &crane).is_err());
}

#[test]
fn the_crane_fails_when_its_petal_folds_are_neither_named_nor_in_a_bird_base() {
    let crane = plan(
        PlanStatus::MoveByMove,
        vec![
            base(KnownBase::Preliminary),
            named(MoveFamily::InsideReverse),
        ],
    );
    assert!(check(Benchmark::Crane, &crane).is_err());
}

#[test]
fn the_crane_needs_move_by_move() {
    let crane = plan(
        PlanStatus::CollapseThenMoves,
        vec![
            collapse(),
            named(MoveFamily::Petal),
            named(MoveFamily::InsideReverse),
        ],
    );
    assert!(check(Benchmark::Crane, &crane).is_err());
}

#[test]
fn a_modern_pattern_passes_with_a_collapse_and_two_named_moves() {
    let two = plan(
        PlanStatus::CollapseThenMoves,
        vec![
            collapse(),
            named(MoveFamily::Valley),
            named(MoveFamily::Squash),
        ],
    );
    assert_eq!(check(Benchmark::Modern, &two), Ok(()));
    let one = plan(
        PlanStatus::CollapseThenMoves,
        vec![collapse(), named(MoveFamily::Valley)],
    );
    assert!(check(Benchmark::Modern, &one).is_err());
    let all_moves = plan(PlanStatus::MoveByMove, vec![named(MoveFamily::Valley)]);
    assert_eq!(check(Benchmark::Modern, &all_moves), Ok(()));
    let collapse_only = plan(PlanStatus::CollapseOnly, vec![collapse()]);
    assert!(check(Benchmark::Modern, &collapse_only).is_err());
}

#[test]
fn kabuto_and_frog_lily_need_move_by_move() {
    for benchmark in [Benchmark::Kabuto, Benchmark::FrogLily] {
        let moves = plan(PlanStatus::MoveByMove, vec![named(MoveFamily::Valley)]);
        assert_eq!(check(benchmark, &moves), Ok(()));
        let collapsed = plan(
            PlanStatus::CollapseThenMoves,
            vec![
                collapse(),
                named(MoveFamily::Valley),
                named(MoveFamily::Valley),
            ],
        );
        assert!(check(benchmark, &collapsed).is_err());
    }
}

#[test]
fn a_plan_fails_without_a_passed_final_proof_or_over_time() {
    let mut unproven = plan(PlanStatus::MoveByMove, vec![named(MoveFamily::Valley)]);
    unproven.summary.final_proof = FinalProof::NotRun;
    assert!(check(Benchmark::Kabuto, &unproven).is_err());
    let mut slow = plan(PlanStatus::MoveByMove, vec![named(MoveFamily::Valley)]);
    slow.summary.time_ms = TIME_LIMIT_MS + 1;
    assert!(check(Benchmark::Kabuto, &slow).is_err());
    slow.summary.time_ms = TIME_LIMIT_MS;
    assert_eq!(check(Benchmark::Kabuto, &slow), Ok(()));
}

#[test]
fn the_guided_gate_passes_a_collapse_only_plan_and_a_known_base() {
    let collapsed = plan(PlanStatus::CollapseOnly, vec![collapse()]);
    assert_eq!(check_guided(&collapsed), Ok(()));
    let based = plan(PlanStatus::MoveByMove, vec![base(KnownBase::Preliminary)]);
    assert_eq!(check_guided(&based), Ok(()));
}

#[test]
fn the_guided_gate_refuses_moves_after_a_collapse_and_a_failed_proof() {
    let moved = plan(
        PlanStatus::CollapseThenMoves,
        vec![collapse(), named(MoveFamily::Valley)],
    );
    assert!(check_guided(&moved).is_err());
    let mut unproven = plan(PlanStatus::CollapseOnly, vec![collapse()]);
    unproven.summary.final_proof = FinalProof::Failed;
    assert!(check_guided(&unproven).is_err());
    let mut slow = plan(PlanStatus::CollapseOnly, vec![collapse()]);
    slow.summary.time_ms = TIME_LIMIT_MS + 1;
    assert!(check_guided(&slow).is_err());
}

fn order(index: usize, plan: Plan) -> OrderReport {
    OrderReport {
        index,
        choice: vec![index],
        authored: false,
        plan,
    }
}

fn explained(mut plan: Plan, by_moves: usize, by_bases: usize, by_collapse: usize) -> Plan {
    plan.summary.folded_creases = 89;
    plan.summary.by_moves = by_moves;
    plan.summary.by_bases = by_bases;
    plan.summary.by_collapse = by_collapse;
    plan
}

/// The crane after round 2 (plan rows 44 and 48): a flat route of plain and
/// reverse folds that ends in a small collapse explains more creases by moves,
/// but the bird base and 9 named moves leaves no crease to a collapse in fewer
/// steps, and step-by-step instructions are the point (row 47).
#[test]
fn the_best_order_leaves_the_fewest_creases_to_a_collapse_then_takes_the_fewest_steps() {
    let mut flat_route = vec![collapse()];
    flat_route.extend((0..15).map(|_| named(MoveFamily::InsideReverse)));
    let mut bird = vec![base(KnownBase::Bird)];
    bird.extend((0..9).map(|_| named(MoveFamily::InsideReverse)));
    let orders = [
        order(
            0,
            explained(plan(PlanStatus::CollapseThenMoves, flat_route), 89, 0, 0),
        ),
        order(1, explained(plan(PlanStatus::MoveByMove, bird), 54, 35, 0)),
    ];
    assert_eq!(best_order(&orders), Some(1));

    let mut collapsed = vec![collapse()];
    collapsed.extend((0..3).map(|_| named(MoveFamily::Valley)));
    let mut based = vec![base(KnownBase::Bird)];
    based.extend((0..12).map(|_| named(MoveFamily::Valley)));
    let orders = [
        order(
            0,
            explained(plan(PlanStatus::CollapseThenMoves, collapsed), 40, 0, 49),
        ),
        order(1, explained(plan(PlanStatus::MoveByMove, based), 30, 59, 0)),
    ];
    assert_eq!(
        best_order(&orders),
        Some(1),
        "a collapse never counts toward the best plan"
    );
}
