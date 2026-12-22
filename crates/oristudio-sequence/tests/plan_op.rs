//! A plan operation lands the engine's own landing three ways: on the state
//! it was named in, on the same form reimported (another root, other face
//! numbers, another model frame), and on the form moved by a variant.

use oristudio_fold::random::{self, Rng};
use oristudio_fold::{
    CompletionLimits, CreasePatternInput, ImportTarget, ImportedPattern, ReverseChoices, Sheet,
    StartSide, State, TuckChoices, VertexChoices, WitnessOrder,
};
use oristudio_sequence::equality::{Mode, same_form};
use oristudio_sequence::plan_op::{EngineOp, Facing, OpRefusal, PlanOp};
use oristudio_sequence::prove::Forward;
use oristudio_sequence::symmetry::{Variant, transformed};

mod support;

const CAP: usize = 4;
const SEEDS: u64 = 40;

fn draw(kind: usize, state: &State, rng: &mut Rng) -> Option<Forward> {
    match kind {
        0 => random::plain_fold(state, rng).map(Forward::Plain),
        1 => random::reverse_fold(state, rng, 0.5)
            .map(|op| Forward::Reverse(op, ReverseChoices::default())),
        2 => random::crimp_fold(state, rng, 0.5)
            .map(|op| Forward::Crimp(op, ReverseChoices::default())),
        3 => random::tuck_fold(state, rng).map(|op| Forward::Tuck(op, TuckChoices::default())),
        _ => random::squash(state, rng).map(|op| Forward::Squash(op, VertexChoices::default())),
    }
}

/// The same form imported from its own crease pattern, turned over when its
/// viewer sees the other side than `state`'s.
fn reimported(state: &State) -> State {
    let re = ImportedPattern::new(
        &CreasePatternInput::of_state(state),
        ImportTarget::Empty {
            start: StartSide::Front,
        },
    )
    .and_then(|p| {
        p.replay(
            &WitnessOrder::of_state(state).unwrap_or_else(|| panic!("no witness")),
            &CompletionLimits::default(),
        )
        .map_err(|e| panic!("{e}"))
    })
    .unwrap_or_else(|e| panic!("{e}"));
    let facing = Facing::of(state).unwrap_or_else(|| panic!("no facing"));
    if facing.check(&re) == Err(OpRefusal::TurnedOver) {
        re.turn_over()
    } else {
        re
    }
}

#[test]
fn a_named_step_lands_on_its_state_a_reimport_and_a_moved_copy() {
    let names = ["plain", "reverse", "crimp", "tuck", "squash"];
    let mut landed = [0usize; 5];
    let (mut orders, mut openings) = ([0usize; 5], [0usize; 5]);
    let mut frames_differ = 0;
    let mut moved = 0;
    for seed in 0..SEEDS {
        let mut rng = Rng::new(seed);
        let Ok(start) = random::folded(&mut rng) else {
            continue;
        };
        let re = reimported(&start);
        same_form(&re, &start, Mode::Replay { allowed: &[] })
            .unwrap_or_else(|d| panic!("seed {seed}: reimport {d}"));
        let square = start.sheet() == &Sheet::square();
        let variant = if square {
            Variant::all()
                .nth(1 + (seed as usize) % 15)
                .unwrap_or(Variant::IDENTITY)
        } else {
            Variant {
                swapped: true,
                ..Variant::IDENTITY
            }
        };
        let moved_start = transformed(&start, variant).unwrap_or_else(|e| panic!("{e}"));
        for kind in 0..5 {
            let Some(forward) = draw(kind, &start, &mut rng) else {
                continue;
            };
            let Ok(landings) = forward.landings(&start, CAP) else {
                continue;
            };
            for (stored, child) in &landings {
                let engine = EngineOp::from(stored.clone());
                let op = PlanOp::name(&start, &engine)
                    .unwrap_or_else(|e| panic!("{} seed {seed}: naming {e}", names[kind]));
                let json = serde_json::to_string(&op).unwrap_or_else(|e| panic!("{e}"));
                let op: PlanOp = serde_json::from_str(&json).unwrap_or_else(|e| panic!("{e}"));
                let label = format!("{} seed {seed}", names[kind]);
                let here = op.apply(&start).unwrap_or_else(|e| panic!("{label}: {e}"));
                same_form(&here, child, Mode::Replay { allowed: &[] })
                    .unwrap_or_else(|d| panic!("{label}: {d}"));
                let there = op
                    .apply(&re)
                    .unwrap_or_else(|e| panic!("{label}, reimported: {e}"));
                same_form(&there, child, Mode::Replay { allowed: &[] })
                    .unwrap_or_else(|d| panic!("{label}, reimported: {d}"));
                if engine
                    .apply(&re)
                    .map_or(true, |s| same_form(&s, child, Mode::Search).is_err())
                {
                    frames_differ += 1;
                }
                let copy = op
                    .transformed(variant)
                    .apply(&moved_start)
                    .unwrap_or_else(|e| panic!("{label}, {variant:?}: {e}"));
                same_form(
                    &copy,
                    &transformed(child, variant).unwrap_or_else(|e| panic!("{e}")),
                    Mode::Replay { allowed: &[] },
                )
                .unwrap_or_else(|d| panic!("{label}, {variant:?}: {d}"));
                moved += 1;
                landed[kind] += 1;
                orders[kind] += usize::from(json.contains("\"order\""));
                openings[kind] += usize::from(json.contains("\"openings\""));
            }
        }
    }
    eprintln!(
        "landed {landed:?} ({names:?}); stored orders {orders:?}, stored openings {openings:?}; {frames_differ} would land elsewhere as the engine's request in the reimport's frame; {moved} moved copies land the moved landing"
    );
    assert!(landed.iter().all(|&n| n > 0), "{landed:?}");
    assert!(frames_differ > 0);
}

/// A proven last move of the search, named on its parent, replays.
#[test]
fn a_proven_plain_fold_named_on_its_parent_lands_the_child() {
    let mut named = 0;
    for step in support::plain_steps(6) {
        for candidate in oristudio_sequence::family::plain::candidates(&step.child, &[]) {
            let op = PlanOp::name(
                &candidate.parent,
                &EngineOp::from(candidate.forward.clone()),
            )
            .unwrap_or_else(|e| panic!("{}: {e}", step.label));
            let landed = op
                .apply(&candidate.parent)
                .unwrap_or_else(|e| panic!("{}: {e}", step.label));
            same_form(&landed, &step.child, Mode::Search)
                .unwrap_or_else(|d| panic!("{}: {d}", step.label));
            named += 1;
        }
    }
    eprintln!("{named} proven plain folds named and replayed");
    assert!(named > 0);
}
