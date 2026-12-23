//! The backwards search's shortcuts (spec 6.2, "Search control"): each one
//! skips work and never changes what the search finds.
#![cfg(feature = "move-search")]

use std::time::Duration;

use oristudio_fold::State;
use oristudio_fold::anchor::SheetSegment;
use oristudio_sequence::equality::{Mode, same_form};
use oristudio_sequence::family::{Candidate, Family, same_segments};
use oristudio_sequence::fold_input::read_fold;
use oristudio_sequence::forms::FormSet;
use oristudio_sequence::search::search;
use oristudio_sequence::sequencer::Limits;
use oristudio_sequence::symmetry::{Symmetry, Variant, transformed};

mod support;

fn finished_states(text: &str, orders: &[usize]) -> Vec<State> {
    let pattern = read_fold(text).unwrap_or_else(|e| panic!("{e}"));
    let set =
        FormSet::enumerate(&pattern, 16, &Default::default()).unwrap_or_else(|e| panic!("{e}"));
    orders
        .iter()
        .filter(|&&order| order < set.len())
        .map(|&order| set.form(order).unwrap_or_else(|e| panic!("{e}")).state)
        .collect()
}

/// Two mirror-image corner folds.
fn corners() -> String {
    support::square_with(&[([0.0, 0.5], [0.5, 0.0], "V"), ([0.5, 0.0], [1.0, 0.5], "V")])
}

/// The finished states the symmetric-group tests plan: two mirror-image
/// corner folds, and kabuto, whose plans repeat moves on mirror-image flaps.
fn symmetric_states() -> Vec<State> {
    let mut states = finished_states(&corners(), &[0, 1, 2, 3]);
    states.extend(finished_states(&support::kabuto_fixture(), &[0, 4]));
    states
}

fn mapped(segments: &[SheetSegment], s: Symmetry) -> Vec<SheetSegment> {
    segments
        .iter()
        .map(|seg| SheetSegment::new(s.point(seg.a), s.point(seg.b)))
        .collect()
}

fn first_match<'a>(found: &'a [Candidate], image: &[SheetSegment]) -> Option<&'a Candidate> {
    found.iter().find(|c| same_segments(&c.explains, image))
}

/// `search::groups` proves each copy of a move on the parent the copy
/// before it leaves, keeping the first candidate that explains the move's
/// image. `candidates_along` must find that same candidate.
#[test]
fn a_copy_found_along_its_image_is_the_one_the_full_list_finds() {
    let (mut compared, mut matched, mut copies) = (0, 0, 0);
    for state in symmetric_states() {
        for family in Family::ALL.iter().copied() {
            let moves = family.candidates(&state, &[]);
            for first in &moves {
                let after = family.candidates(&first.parent, &[]);
                for s in Symmetry::all() {
                    let image = mapped(&first.explains, s);
                    for (copy, child, full) in
                        [(false, &state, &moves), (true, &first.parent, &after)]
                    {
                        let expected = first_match(full, &image);
                        let along = family.candidates_along(child, &image, &[]);
                        let got = first_match(&along, &image);
                        compared += 1;
                        match (expected, got) {
                            (None, None) => {}
                            (Some(e), Some(g)) => {
                                matched += 1;
                                copies += usize::from(copy && s != Symmetry::IDENTITY);
                                assert_eq!(e.family, g.family);
                                assert_eq!(e.forward, g.forward);
                                assert!(same_form(&e.parent, &g.parent, Mode::Search).is_ok());
                            }
                            (e, g) => panic!(
                                "{} under {s:?}: the full list finds {}, along finds {}",
                                family.name(),
                                e.is_some(),
                                g.is_some()
                            ),
                        }
                    }
                }
            }
        }
    }
    eprintln!("{compared} images compared, {matched} with a match, {copies} of them a copy");
    assert!(copies > 0, "some copy has a match, so the test can see one");
}

/// The sheet symmetries, other than the identity, that map `state` to
/// itself.
fn symmetries_of(state: &State) -> Vec<Variant> {
    Symmetry::all()
        .filter(|&s| s != Symmetry::IDENTITY)
        .map(|symmetry| Variant {
            symmetry,
            swapped: false,
        })
        .filter(|&v| {
            transformed(state, v).is_ok_and(|image| same_form(&image, state, Mode::Search).is_ok())
        })
        .collect()
}

fn images(a: &State, b: &State, symmetries: &[Variant]) -> bool {
    symmetries
        .iter()
        .any(|&v| transformed(a, v).is_ok_and(|image| same_form(&image, b, Mode::Search).is_ok()))
}

/// Spec 6.2 ("Remember visited states by their canonical keys"): a state
/// and its image under a symmetry of the sheet that maps the finished form
/// to itself have images of each other's subtrees, so the search keeps one
/// of them. Two mirror-image corner folds below a fold across the top:
/// undoing either corner gives two mirror-image states, and only one is
/// reached before the search ends flat.
#[test]
fn a_mirror_image_of_a_reached_state_is_not_reached_again() {
    let text = support::square_with(&[
        ([0.0, 0.5], [0.5, 0.0], "V"),
        ([0.5, 0.0], [1.0, 0.5], "V"),
        ([0.0, 0.75], [1.0, 0.75], "V"),
    ]);
    let pattern = read_fold(&text).unwrap_or_else(|e| panic!("{e}"));
    let set =
        FormSet::enumerate(&pattern, 1, &Default::default()).unwrap_or_else(|e| panic!("{e}"));
    let finished = set.form(0).unwrap_or_else(|e| panic!("{e}")).state;
    let symmetries = symmetries_of(&finished);
    assert!(!symmetries.is_empty(), "the corners are mirror images");
    let undone: Vec<State> = Family::Plain
        .candidates(&finished, &[])
        .into_iter()
        .map(|c| c.parent)
        .collect();
    let pair = undone
        .iter()
        .enumerate()
        .find_map(|(i, a)| {
            undone[i + 1..]
                .iter()
                .find(|b| images(a, b, &symmetries))
                .map(|b| (a, b))
        })
        .unwrap_or_else(|| panic!("two undos are mirror images"));
    let limits = Limits {
        max_states: 200,
        time_budget: Duration::from_secs(1_000_000),
    };
    let result = search(&finished, &[], None, &limits, &support::StepClock::new());
    let reached = |s: &State| {
        result
            .nodes
            .iter()
            .filter(|n| same_form(&n.state, s, Mode::Search).is_ok())
            .count()
    };
    assert_eq!(
        reached(pair.0) + reached(pair.1),
        1,
        "one of the mirror images is reached"
    );
    for (i, a) in result.nodes.iter().enumerate() {
        for b in &result.nodes[i + 1..] {
            assert!(
                !images(&a.state, &b.state, &symmetries),
                "two reached states are images of each other"
            );
        }
    }
    assert!(
        result.nodes.iter().any(|n| n.is_flat()),
        "the search still ends flat"
    );
}
