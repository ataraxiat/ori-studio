//! A plain fold tucked under one face (`Placement::Under`) after a flat
//! crease splits that face's layer. A precrease does not change which paper
//! can move where, so the tuck that lands on the uncreased book lands the
//! same way on the precreased one: the target is read as its flat layer.

mod support;

use oristudio_fold::{
    CompletionLimits, Direction, FoldPlacementSearch, Placement, Seed, Sheet, StartSide, State,
};
use support::*;

use Direction::{Mountain, Valley};

fn book(precreases: &[f64]) -> State {
    let mut state =
        State::flat(Sheet::square(), StartSide::Front).unwrap_or_else(|e| panic!("{e}"));
    for &y in precreases {
        state = precrease(&state, &all(y_eq(y), [0.5, 0.0], Valley)).state;
    }
    fold(&state, &all(x_eq(0.5), [0.75, 0.5], Valley)).state
}

/// The bottom layer's corner, valley-folded up and tucked under the top
/// layer, named at a sheet point the precrease leaves on the far side of the
/// block.
#[test]
fn a_tuck_under_a_layer_a_flat_crease_splits_lands() {
    let line = through([0.0, 0.3], [0.3, 0.0]);
    let tuck = all(line, [0.0, 0.0], Valley)
        .with_seed(Seed::Flaps {
            at: vec![[0.02, 0.02]],
        })
        .with_placement(Placement::Under { at: [0.75, 0.5] });
    for precreases in [vec![], vec![0.1]] {
        let state = book(&precreases);
        let landed = state
            .fold(&tuck)
            .unwrap_or_else(|e| panic!("precreases {precreases:?}: {e} ({:?})", e.refusal));
        assert_valid(&landed.state);
        for at in [[0.75, 0.5], [0.95, 0.02]] {
            let top = face(&landed.state, at);
            let under: Vec<Option<bool>> = landed
                .report
                .moving_faces
                .iter()
                .map(|&m| landed.state.above(m, top))
                .collect();
            assert!(
                under.contains(&Some(false)) && !under.contains(&Some(true)),
                "precreases {precreases:?}: the corner lies under the top layer at {at:?}: {under:?}"
            );
        }
    }
}

/// The left half folded over the right, `creased` through both layers at
/// x = 0.75 or not.
fn book_creased_at_three_quarters(creased: bool) -> State {
    let state = State::flat(Sheet::square(), StartSide::Front).unwrap_or_else(|e| panic!("{e}"));
    let state = fold(&state, &all(x_eq(0.5), [0.25, 0.5], Valley)).state;
    if !creased {
        return state;
    }
    precrease(&state, &all(x_eq(0.75), [0.9, 0.5], Valley)).state
}

/// The bottom layer's right piece folded along the precrease, tucked against
/// the piece it is joined to across that crease: it lands as on the book
/// without the precrease, the top layer staying (under the bottom layer, a
/// fold down; over it, inside the book). The placement search, which reads
/// the target as the compound tuck does, offers each of those orders as the
/// only one in its direction.
#[test]
fn a_tuck_along_a_flat_crease_lands_as_on_the_uncreased_book() {
    let creased = book_creased_at_three_quarters(true);
    let plain = book_creased_at_three_quarters(false);
    for (placement, searched) in [
        (Placement::Under { at: [0.6, 0.5] }, Mountain),
        (Placement::Over { at: [0.6, 0.5] }, Valley),
    ] {
        let op = all(x_eq(0.75), [0.9, 0.5], Valley)
            .with_seed(Seed::Flaps {
                at: vec![[0.9, 0.5]],
            })
            .with_placement(placement.clone());
        let landed = fold(&creased, &op);
        assert_valid(&landed.state);
        assert!(
            same_layers(&landed.state, &fold(&plain, &op).state),
            "{placement:?}: lands as without the precrease"
        );
        let mut search = FoldPlacementSearch::new(
            &creased,
            &all(x_eq(0.75), [0.9, 0.5], searched).with_seed(Seed::Flaps {
                at: vec![[0.9, 0.5]],
            }),
        );
        while !search.count().exact {
            search.advance(&CompletionLimits::default(), 128, 1024);
        }
        let [only] = search.candidates() else {
            panic!("{searched:?}: {} orders", search.candidates().len());
        };
        assert!(
            same_layers(&landed.state, &only.state),
            "{placement:?}: the search's {searched:?} order"
        );
    }
}

/// A sheet folded at x = 0.3, tucked under a point the fold moves: with a
/// precrease at x = 0.6 the face holding that point moves entirely, but its
/// layer does not, and the tuck lands as on the sheet without the precrease.
#[test]
fn a_tuck_under_a_face_the_fold_moves_lands_as_on_the_uncreased_sheet() {
    let sheet = State::flat(Sheet::square(), StartSide::Front).unwrap_or_else(|e| panic!("{e}"));
    let creased = precrease(&sheet, &all(x_eq(0.6), [0.9, 0.5], Valley)).state;
    let op = all(x_eq(0.3), [0.9, 0.5], Valley)
        .with_seed(Seed::Flaps {
            at: vec![[0.9, 0.5]],
        })
        .with_placement(Placement::Under { at: [0.9, 0.5] });
    let landed = fold(&creased, &op);
    assert_valid(&landed.state);
    assert!(same_layers(&landed.state, &fold(&sheet, &op).state));
}
