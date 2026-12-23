use oristudio_fold::anchor::SheetSegment;
use oristudio_fold::{
    CompletionLimits, CreaseKind, CreasePatternInput, Direction, ImportTarget, ImportedPattern,
    Letter, Side, StartSide, State,
};
use oristudio_sequence::equality::{FormDifference, FormKey, Mode, same_form};
use oristudio_sequence::fold_input::read_fold;
use oristudio_sequence::forms::{DEFAULT_ORDERS, FormSet};
use support::{classics, fold, line, square};

mod support;

const REPLAY: Mode<'static> = Mode::Replay { allowed: &[] };

/// Every order the state's own crease pattern folds to, imported afresh.
fn reimported(state: &State) -> Vec<State> {
    let input = CreasePatternInput::of_state(state);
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
    let (picks, more) = completions.picks(256);
    assert!(!more, "more than 256 orders");
    picks
        .iter()
        .map(|pick| {
            let order = completions
                .order(pick)
                .unwrap_or_else(|| panic!("no order"));
            pattern.state(order).unwrap_or_else(|e| panic!("{e}"))
        })
        .collect()
}

#[test]
fn a_state_reimported_from_its_crease_pattern_is_one_of_its_orders() {
    let (mut checked, mut ambiguous) = (0, 0);
    for classic in classics() {
        for (step, state) in classic.path.iter().enumerate() {
            let orders = reimported(state);
            ambiguous += usize::from(orders.len() > 1);
            let equal: Vec<usize> = orders
                .iter()
                .enumerate()
                .filter(|(_, other)| same_form(state, other, Mode::Search).is_ok())
                .map(|(i, _)| i)
                .collect();
            assert_eq!(
                equal.len(),
                1,
                "{} step {step}: {} orders, equal: {equal:?}",
                classic.name,
                orders.len()
            );
            let other = &orders[equal[0]];
            assert_eq!(FormKey::of(state), FormKey::of(other));
            assert_eq!(same_form(other, state, Mode::Search), Ok(()));
            checked += 1;
        }
    }
    assert!(checked >= 14, "{checked} states");
    assert!(ambiguous > 0, "no state has a second order to tell apart");
    eprintln!("{checked} states, {ambiguous} with more than one order");
}

#[test]
fn kabutos_nine_orders_are_pairwise_different_by_their_layers() {
    let pattern = read_fold(&support::kabuto_fixture()).expect("kabuto");
    let set =
        FormSet::enumerate(&pattern, DEFAULT_ORDERS, &CompletionLimits::default()).expect("forms");
    let states: Vec<State> = (0..set.len())
        .map(|i| set.form(i).expect("form").state)
        .collect();
    assert_eq!(states.len(), 9);
    for (i, a) in states.iter().enumerate() {
        assert_eq!(same_form(a, a, REPLAY), Ok(()));
        for b in &states[i + 1..] {
            assert_eq!(FormKey::of(a), FormKey::of(b), "same creases, same key");
            for (x, y) in [(a, b), (b, a)] {
                let difference = same_form(x, y, Mode::Search);
                assert!(
                    matches!(
                        difference,
                        Err(FormDifference::Layers {
                            first: Some(f),
                            second: Some(s),
                            ..
                        }) if f != s
                    ),
                    "{difference:?}"
                );
            }
        }
    }
}

#[test]
fn one_changed_letter_is_a_crease_difference() {
    let diagonal = line(
        [
            std::f64::consts::FRAC_1_SQRT_2,
            -std::f64::consts::FRAC_1_SQRT_2,
        ],
        0.0,
    );
    let valley = fold(&square(), diagonal, Side::Positive, Direction::Valley);
    let mountain = fold(&square(), diagonal, Side::Positive, Direction::Mountain);
    let Err(FormDifference::Crease { first, second, .. }) =
        same_form(&valley, &mountain, Mode::Search)
    else {
        panic!("not a crease difference");
    };
    assert_eq!(first, Some(CreaseKind::Folded(Letter::Valley)));
    assert_eq!(second, Some(CreaseKind::Folded(Letter::Mountain)));
}

#[test]
fn one_swapped_layer_pair_is_a_layer_difference() {
    // Two edges folded to overlap in the middle: whichever is folded last
    // lies on top, and nothing else differs.
    let left = |s: &State| fold(s, line([1.0, 0.0], 0.3), Side::Negative, Direction::Valley);
    let right = |s: &State| fold(s, line([1.0, 0.0], 0.7), Side::Positive, Direction::Valley);
    let right_on_top = right(&left(&square()));
    let left_on_top = left(&right(&square()));
    assert_eq!(FormKey::of(&right_on_top), FormKey::of(&left_on_top));
    let difference = same_form(&right_on_top, &left_on_top, Mode::Search);
    assert!(
        matches!(difference, Err(FormDifference::Layers { first: Some(f), second: Some(s), .. }) if f != s),
        "{difference:?}"
    );
}

#[test]
fn a_mirror_image_is_a_different_form() {
    let fold_at =
        |x: f64, side: Side| fold(&square(), line([1.0, 0.0], x), side, Direction::Valley);
    let left = fold_at(0.3, Side::Negative);
    let right = fold_at(0.7, Side::Positive);
    assert_ne!(FormKey::of(&left), FormKey::of(&right));
    assert!(matches!(
        same_form(&left, &right, Mode::Search),
        Err(FormDifference::Crease { .. })
    ));
}

#[test]
fn the_view_is_ignored() {
    let book = fold(
        &square(),
        line([1.0, 0.0], 0.5),
        Side::Positive,
        Direction::Valley,
    );
    let seen_otherwise = book.turn_over().rotate(1.0);
    assert_eq!(same_form(&book, &seen_otherwise, Mode::Search), Ok(()));
    assert_eq!(same_form(&book, &seen_otherwise, REPLAY), Ok(()));
}

#[test]
fn an_added_flat_crease_counts_only_in_replay() {
    let book = fold(
        &square(),
        line([1.0, 0.0], 0.5),
        Side::Positive,
        Direction::Valley,
    );
    let creased = book
        .precrease(&oristudio_fold::PlainFold::new(
            line([0.0, 1.0], 0.5),
            Side::Positive,
            Direction::Valley,
        ))
        .unwrap_or_else(|e| panic!("{e}"))
        .state;
    assert!(
        creased.creases().len() > book.creases().len() + 1,
        "the precrease splits the fold"
    );
    assert_eq!(FormKey::of(&book), FormKey::of(&creased));
    assert_eq!(same_form(&book, &creased, Mode::Search), Ok(()));
    assert_eq!(same_form(&creased, &book, Mode::Search), Ok(()));
    let Err(FormDifference::Crease { first, second, .. }) = same_form(&book, &creased, REPLAY)
    else {
        panic!("not a crease difference");
    };
    assert_eq!(first, None);
    assert!(matches!(second, Some(CreaseKind::Flat(_))), "{second:?}");
    let helper = [SheetSegment::new([0.0, 0.5], [1.0, 0.5])];
    let allowed = Mode::Replay { allowed: &helper };
    assert_eq!(same_form(&book, &creased, allowed), Ok(()));
    assert_eq!(same_form(&creased, &book, allowed), Ok(()));
}

/// The visited set looks a state's images up by key before it builds them,
/// so the key read off a state for a variant must be the moved state's own.
#[test]
fn a_key_read_for_a_variant_is_the_moved_states_key() {
    use oristudio_sequence::symmetry::{Variant, transformed};
    let mut checked = 0;
    for classic in classics() {
        for state in &classic.path {
            for v in Variant::all() {
                let moved = transformed(state, v).unwrap_or_else(|e| panic!("{e}"));
                assert_eq!(
                    FormKey::of_image(state, v),
                    FormKey::of(&moved),
                    "{} under {v:?}",
                    classic.name
                );
                checked += 1;
            }
        }
    }
    assert!(checked > 100, "{checked}");
}

/// A collapse from a sheet with more flat creases than the target's lands
/// the same form: here flat creases along both diagonals of the halves'
/// overlap run through its centre and every point halfway to a corner.
#[test]
fn flat_creases_through_every_usual_probe_leave_the_layers_readable() {
    let book = fold(
        &square(),
        line([0.0, 1.0], 0.5),
        Side::Positive,
        Direction::Valley,
    );
    let mut flat = square();
    for (a, b) in [([0.0, 0.5], [1.0, 1.0]), ([1.0, 0.5], [0.0, 1.0])] {
        let diagonal =
            oristudio_geometry::Line::from_points(a, b).unwrap_or_else(|| panic!("no line"));
        flat = flat
            .precrease(&oristudio_fold::PlainFold::new(
                diagonal,
                Side::Positive,
                Direction::Valley,
            ))
            .unwrap_or_else(|e| panic!("{e}"))
            .state;
    }
    let creased = fold(
        &flat,
        line([0.0, 1.0], 0.5),
        Side::Positive,
        Direction::Valley,
    );
    assert_eq!(same_form(&book, &creased, Mode::Search), Ok(()));
    assert_eq!(same_form(&creased, &book, Mode::Search), Ok(()));
}
