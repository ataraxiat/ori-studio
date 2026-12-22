//! Spec 6.6 and 9: the final proof, and the never-lie tests a plan must
//! fail when one of its steps is corrupted.

use oristudio_fold::{
    CompletionLimits, CreasePatternInput, ImportKind, ImportSegment, ImportSpace, ImportTarget,
    ImportedPattern, Letter, Sheet, SheetSegment, StartSide, State, WitnessOrder,
};
use oristudio_sequence::equality::{Mode, same_form};
use oristudio_sequence::final_proof::{ProofFailure, ProofStep, final_proof};
use oristudio_sequence::plan_op::{Facing, OpRefusal, PlanOp, PlanSequence};
use serde_json::Value;

mod support;

/// The authored order's index among the imported orders (fixture README).
const AUTHORED_ORDER: usize = 5861;

fn frog_lily_osf() -> Value {
    let path = support::repo_root().join("tests/fixtures/cp-instructions/frog-lily.osf");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("frog-lily.osf: {e}"))
}

fn blank() -> State {
    State::flat(Sheet::square(), StartSide::Front).unwrap_or_else(|e| panic!("{e}"))
}

fn frog_lily_fold() -> Value {
    let path = support::repo_root().join("tests/fixtures/cp-instructions/frog-lily.fold");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("frog-lily.fold: {e}"))
}

/// The authored lily as the fixture defines it: `frog-lily.fold` imported
/// with each `F` a flat crease remembering its hinted letter, at the authored
/// order among the 7056.
fn authored_lily() -> State {
    let fold = frog_lily_fold();
    let coords: Vec<[f64; 2]> =
        serde_json::from_value(fold["vertices_coords"].clone()).unwrap_or_else(|e| panic!("{e}"));
    let edges: Vec<[usize; 2]> =
        serde_json::from_value(fold["edges_vertices"].clone()).unwrap_or_else(|e| panic!("{e}"));
    let assignments: Vec<String> =
        serde_json::from_value(fold["edges_assignment"].clone()).unwrap_or_else(|e| panic!("{e}"));
    let hints: Vec<u8> =
        serde_json::from_value(fold["oristudio:edges_fold_direction_hint"].clone())
            .unwrap_or_else(|e| panic!("{e}"));
    let segments = edges
        .iter()
        .zip(&assignments)
        .zip(&hints)
        .map(|((&[a, b], assignment), hint)| ImportSegment {
            from: coords[a],
            to: coords[b],
            kind: match (assignment.as_str(), hint) {
                ("B", _) => ImportKind::Border,
                ("M", _) => ImportKind::Mountain,
                ("V", _) => ImportKind::Valley,
                ("F", 1) => ImportKind::Unassigned {
                    hint: Some(Letter::Mountain),
                },
                ("F", _) => ImportKind::Unassigned {
                    hint: Some(Letter::Valley),
                },
                (other, _) => panic!("an edge {other}"),
            },
        })
        .collect();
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
    .unwrap_or_else(|e| panic!("{e}"));
    let completions = pattern
        .complete(&CompletionLimits::default())
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(completions.count().orders, 7056);
    let (picks, _) = completions.picks(AUTHORED_ORDER + 1);
    let order = completions
        .order(&picks[AUTHORED_ORDER])
        .unwrap_or_else(|| panic!("no order {AUTHORED_ORDER}"));
    pattern.state(order).unwrap_or_else(|e| panic!("{e}"))
}

/// `frog-lily.fold`'s flat lines (`F`), which its finished form leaves out.
fn frog_lily_flat() -> Vec<SheetSegment> {
    let fold = frog_lily_fold();
    let coords: Vec<[f64; 2]> =
        serde_json::from_value(fold["vertices_coords"].clone()).unwrap_or_else(|e| panic!("{e}"));
    let edges: Vec<[usize; 2]> =
        serde_json::from_value(fold["edges_vertices"].clone()).unwrap_or_else(|e| panic!("{e}"));
    let assignments: Vec<String> =
        serde_json::from_value(fold["edges_assignment"].clone()).unwrap_or_else(|e| panic!("{e}"));
    edges
        .iter()
        .zip(&assignments)
        .filter(|(_, a)| a.as_str() == "F")
        .map(|(&[a, b], _)| SheetSegment::new(coords[a], coords[b]))
        .collect()
}

fn frog_lily_ops() -> Vec<PlanOp> {
    let osf = frog_lily_osf();
    support::osf::plan_ops(&blank(), support::osf::steps(&osf)).0
}

fn steps(ops: &[PlanOp]) -> Vec<ProofStep<'_>> {
    ops.iter().map(|op| ProofStep { op, lands: None }).collect()
}

#[test]
fn every_frog_lily_step_named_by_the_sheet_lands_what_the_engine_lands() {
    let osf = frog_lily_osf();
    let mut state = blank();
    for step in support::osf::steps(&osf) {
        let engine = support::osf::engine_op(&state, step);
        let direct = engine
            .apply(&state)
            .unwrap_or_else(|e| panic!("step {}: {e}", step["id"]));
        let op = PlanOp::name(&state, &engine).unwrap_or_else(|e| panic!("{e}"));
        let named = op.apply(&state).unwrap_or_else(|e| panic!("{e}"));
        same_form(&named, &direct, Mode::Replay { allowed: &[] })
            .unwrap_or_else(|d| panic!("step {}: {d}", step["id"]));
        state = direct;
    }
}

#[test]
fn the_frog_lily_replayed_as_plan_operations_is_the_authored_lily() {
    let ops = frog_lily_ops();
    assert_eq!(ops.len(), 54);
    let json = serde_json::to_string(&PlanSequence {
        start: StartSide::Front,
        ops: ops.clone(),
    })
    .unwrap_or_else(|e| panic!("{e}"));
    let read: PlanSequence = serde_json::from_str(&json).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(read.ops, ops, "a plan operation survives JSON");

    let replayed = final_proof(&blank(), &steps(&read.ops), &authored_lily(), &[])
        .unwrap_or_else(|e| panic!("{e}"));
    eprintln!(
        "frog-lily: 54 plan operations replayed from a blank sheet land the authored lily (order {AUTHORED_ORDER} of 7056), flat creases included; {} precrease segments allowed",
        replayed.allowed.len()
    );
}

/// Plan decision 18: a finished form read from a pattern whose flat lines
/// are no target has none of the flat creases the plan's moves leave, and
/// the final proof accepts them only along the pattern's `F` lines.
#[test]
fn flat_creases_a_move_leaves_pass_only_along_the_patterns_flat_lines() {
    let ops = frog_lily_ops();
    let lily = PlanSequence {
        start: StartSide::Front,
        ops: ops.clone(),
    }
    .replay(Sheet::square())
    .unwrap_or_else(|e| panic!("{e}"));
    let last = lily.last().unwrap_or_else(|| panic!("no state"));
    let mut input = CreasePatternInput::of_state(last);
    input.segments.retain(|s| {
        !matches!(
            s.kind,
            ImportKind::Unassigned { .. } | ImportKind::CreaseMark { .. }
        )
    });
    let pattern = ImportedPattern::new(
        &input,
        ImportTarget::Empty {
            start: StartSide::Front,
        },
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let witnessed = WitnessOrder::of_state(last).unwrap_or_else(|| panic!("no witness"));
    let unordered = pattern.unordered();
    let merged: Vec<_> = witnessed
        .faces
        .iter()
        .map(|&p| unordered.face_at(p))
        .collect();
    let mut kept: Vec<usize> = Vec::new();
    let renumbered: Vec<u32> = merged
        .iter()
        .enumerate()
        .map(|(i, m)| match kept.iter().position(|&k| merged[k] == *m) {
            Some(at) => at as u32,
            None => {
                kept.push(i);
                (kept.len() - 1) as u32
            }
        })
        .collect();
    let mut orders: Vec<(u32, u32, i8)> = Vec::new();
    for &(f, g, sign) in &witnessed.orders {
        let (f, g) = (renumbered[f as usize], renumbered[g as usize]);
        if f != g
            && !orders
                .iter()
                .any(|&(a, b, _)| (a, b) == (f, g) || (a, b) == (g, f))
        {
            orders.push((f, g, sign));
        }
    }
    let without_flat = pattern
        .replay(
            &WitnessOrder {
                faces: kept.iter().map(|&i| witnessed.faces[i]).collect(),
                orders,
            },
            &CompletionLimits::default(),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let refused = final_proof(&blank(), &steps(&ops), &without_flat, &[])
        .expect_err("flat creases the moves leave, with no flat line to allow them");
    eprintln!("no flat lines: {refused}");
    assert!(matches!(refused, ProofFailure::Finished { step: 54, .. }));
    final_proof(&blank(), &steps(&ops), &without_flat, &frog_lily_flat())
        .unwrap_or_else(|e| panic!("with the F lines: {e}"));
}

/// A plan with one corruption, and the step index it starts at.
fn corrupted(ops: &[PlanOp], name: &str) -> Vec<PlanOp> {
    let mut ops = ops.to_vec();
    match name {
        "moved line" => match &mut ops[44] {
            PlanOp::Fold { line, .. } => line.a[0] += 0.01,
            other => panic!("step 45 is {other:?}"),
        },
        "flipped direction" => match &mut ops[44] {
            PlanOp::Fold { direction, .. } => *direction = direction.opposite(),
            other => panic!("step 45 is {other:?}"),
        },
        "dropped step" => {
            ops.remove(46);
        }
        "swapped fold and turn-over" => ops.swap(44, 45),
        "swapped book fold and narrowing fold" => ops.swap(29, 30),
        other => panic!("no corruption {other}"),
    }
    ops
}

#[test]
fn a_corrupted_frog_lily_step_fails_the_final_proof() {
    let ops = frog_lily_ops();
    let lily = authored_lily();
    for name in [
        "moved line",
        "flipped direction",
        "dropped step",
        "swapped fold and turn-over",
        "swapped book fold and narrowing fold",
    ] {
        let bad = corrupted(&ops, name);
        let failure = final_proof(&blank(), &steps(&bad), &lily, &[])
            .expect_err(&format!("the {name} passed the final proof"));
        eprintln!("{name}: fails at step {}: {failure}", failure.step());
    }
}

/// The search's states are imports and Collapse rewrites, whose roots,
/// face numbers and frames are not the replay's. A step named on such a
/// state must land the same form when the replay applies it.
#[test]
fn steps_named_on_a_reimported_frog_base_replay_on_the_folded_one() {
    let osf = frog_lily_osf();
    let stored = support::osf::steps(&osf);
    let (_, folded) = support::osf::plan_ops(&blank(), stored);
    let frog = &folded[29];
    let reimported = ImportedPattern::new(
        &CreasePatternInput::of_state(frog),
        ImportTarget::Empty {
            start: StartSide::Front,
        },
    )
    .unwrap_or_else(|e| panic!("{e}"))
    .replay(
        &WitnessOrder::of_state(frog).unwrap_or_else(|| panic!("no witness")),
        &CompletionLimits::default(),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    same_form(&reimported, frog, Mode::Replay { allowed: &[] })
        .unwrap_or_else(|d| panic!("the reimport is another form: {d}"));
    let root_at = |s: &State| s.face_witness(s.root());
    eprintln!(
        "frog base: root witness {:?}, root front up {:?}, view flipped {}; reimported: root witness {:?}, root front up {:?}, view flipped {}",
        root_at(frog),
        frog.front_up(frog.root()),
        frog.view().flipped,
        root_at(&reimported),
        reimported.front_up(reimported.root()),
        reimported.view().flipped,
    );

    let (mut searched, mut replayed) = (reimported, frog.clone());
    let mut frame_dependent = 0;
    for (index, step) in stored.iter().enumerate().skip(29) {
        let facing = Facing::of(&searched).unwrap_or_else(|| panic!("no facing"));
        if index == 29 && facing.check(&replayed) == Err(OpRefusal::TurnedOver) {
            searched = searched.turn_over();
        }
        let engine = support::osf::engine_op(&searched, step);
        let op = PlanOp::name(&searched, &engine).unwrap_or_else(|e| panic!("step {index}: {e}"));
        let next_replayed = op
            .apply(&replayed)
            .unwrap_or_else(|e| panic!("step {index}: {e}"));
        let next_searched = engine
            .apply(&searched)
            .unwrap_or_else(|e| panic!("step {index}: {e}"));
        same_form(
            &next_replayed,
            &next_searched,
            Mode::Replay { allowed: &[] },
        )
        .unwrap_or_else(|d| panic!("step {index}: {d}"));
        if engine.apply(&replayed).map_or(true, |s| {
            same_form(&s, &next_searched, Mode::Search).is_err()
        }) {
            frame_dependent += 1;
        }
        (searched, replayed) = (next_searched, next_replayed);
    }
    eprintln!(
        "lily steps named on the reimport and replayed on the folded frog base: 25 land the same form; {frame_dependent} of them, applied in the reimport's model frame, would not"
    );
    same_form(&replayed, &folded[54], Mode::Replay { allowed: &[] })
        .unwrap_or_else(|d| panic!("{d}"));
    assert!(frame_dependent > 0, "the frames differ somewhere");
}
