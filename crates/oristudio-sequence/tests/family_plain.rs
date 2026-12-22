//! Family 1, valley and mountain folds (spec 8.2 Phase 2): round trip,
//! rejection and determinism.

use oristudio_fold::{Direction, PlainFold, Seed, Side, State};
use oristudio_geometry::Line;
use oristudio_sequence::equality::{FormKey, Mode, same_form};
use oristudio_sequence::family::Candidate;
use oristudio_sequence::family::plain::candidates;
use oristudio_sequence::prove::{Forward, Unproven, prove};

mod support;

const CAP: usize = 8;
const RANDOM_SEQUENCES: u64 = 60;
/// `frog-lily.osf`'s steps up to the lily's second pair of narrowing folds:
/// six book folds of the frog base and three of the lily, with the plain
/// folds between them.
const FROG_LILY_STEPS: usize = 36;

/// The plain steps the rejection tests alter: the classic and random ones,
/// and frog-lily's, whose book folds create no crease.
fn rejection_steps() -> Vec<support::PlainStep> {
    let mut steps = support::plain_steps(20);
    steps.extend(support::osf::frog_lily_plain_steps(FROG_LILY_STEPS));
    steps
}

/// A book fold turns layers over along a line that already holds creases:
/// it creates none, and unfolds and refolds creases on the line.
fn is_book_fold(step: &support::PlainStep) -> bool {
    let diff = step.parent.crease_diff(&step.child);
    diff.added.is_empty() && !diff.unfolded.is_empty() && !diff.refolded.is_empty()
}

fn has_parent(found: &[Candidate], parent: &State) -> bool {
    found
        .iter()
        .any(|c| same_form(&c.parent, parent, Mode::Search).is_ok())
}

/// A step whose fold only unfolds leaves no folded crease of its own in the
/// child, so no plain fold of the child's lines undoes it.
fn only_unfolds(step: &support::PlainStep) -> bool {
    let diff = step.parent.crease_diff(&step.child);
    diff.added.is_empty() && diff.refolded.is_empty()
}

#[test]
fn every_plain_fold_is_undone_to_its_parent() {
    let steps = support::plain_steps(RANDOM_SEQUENCES);
    let (mut classic, mut random, mut skipped) = (0, 0, 0);
    let mut missed = Vec::new();
    for step in &steps {
        if only_unfolds(step) {
            skipped += 1;
            continue;
        }
        let found = candidates(&step.child);
        if !has_parent(&found, &step.parent) {
            missed.push(format!("{} ({} candidates)", step.label, found.len()));
        }
        for candidate in &found {
            assert!(
                !candidate.explains.is_empty(),
                "{}: explains nothing",
                step.label
            );
        }
        if step.label.starts_with("random") {
            random += 1;
        } else {
            classic += 1;
        }
    }
    eprintln!(
        "round trip: {classic} classic and {random} random plain folds, {skipped} unfold-only steps skipped, {} missed",
        missed.len()
    );
    assert!(missed.is_empty(), "parents not found: {missed:#?}");
    assert!(
        classic >= 9 && random >= 150,
        "{classic} classic, {random} random"
    );
}

/// Frog-lily's plain folds, book folds included: the inverse of a book
/// fold is another one, which unfolds and refolds creases on its line.
#[test]
fn every_frog_lily_plain_fold_is_undone_to_its_parent() {
    let steps = support::osf::frog_lily_plain_steps(FROG_LILY_STEPS);
    let books = steps.iter().filter(|s| is_book_fold(s)).count();
    let missed: Vec<String> = steps
        .iter()
        .filter(|step| !has_parent(&candidates(&step.child), &step.parent))
        .map(|step| {
            let kind = if is_book_fold(step) {
                "book fold"
            } else {
                "fold"
            };
            format!("{} ({kind})", step.label)
        })
        .collect();
    eprintln!(
        "frog-lily round trip: {} plain folds, {books} of them book folds, {} missed",
        steps.len(),
        missed.len()
    );
    assert!(missed.is_empty(), "parents not found: {missed:#?}");
    assert!(books >= 9, "{books} book folds");
}

fn other(direction: Direction) -> Direction {
    match direction {
        Direction::Valley => Direction::Mountain,
        Direction::Mountain => Direction::Valley,
    }
}

/// The other direction folds the other letter, so it must not prove the
/// child, nor the original fold the child it lands. A depth fold the other
/// way takes the bottom layers instead of the top ones and can land the
/// same form: that is no altered letter, and is skipped.
#[test]
fn an_altered_letter_is_not_accepted() {
    let (mut checked, mut same) = (0, 0);
    for step in rejection_steps() {
        let mut altered = step.fold.clone();
        altered.direction = other(altered.direction);
        let Ok(landed) = step.parent.fold(&altered) else {
            continue;
        };
        if same_form(&landed.state, &step.child, Mode::Search).is_ok() {
            same += 1;
            continue;
        }
        let original = Forward::Plain(step.fold.clone());
        assert!(
            prove(&step.parent, &Forward::Plain(altered), &step.child, CAP).is_err(),
            "{}: the other direction proves the child",
            step.label
        );
        assert!(
            prove(&step.parent, &original, &landed.state, CAP).is_err(),
            "{}: the fold proves the child with the other letter",
            step.label
        );
        for candidate in candidates(&landed.state) {
            assert!(
                !(candidate.forward == original
                    && same_form(&candidate.parent, &step.parent, Mode::Search).is_ok()),
                "{}: the child with the other letter is explained by the original fold",
                step.label
            );
        }
        checked += 1;
    }
    eprintln!("altered letters: {checked} checked, {same} the same form");
    assert!(checked > 20, "{checked}");
}

/// Two edge flaps folded to overlap, the right one last and on top: the
/// left one cannot swing back out past it.
#[test]
fn a_fold_whose_flap_is_blocked_is_not_accepted() {
    let at = |x: f64| support::line([1.0, 0.0], x);
    let left = |s: &State| support::fold(s, at(0.3), Side::Negative, Direction::Valley);
    let right = |s: &State| support::fold(s, at(0.7), Side::Positive, Direction::Valley);
    let right_on_top = right(&left(&support::square()));
    let right_only = right(&support::square());
    let lower_flap = [0.15, 0.5];
    for direction in [Direction::Valley, Direction::Mountain] {
        let blocked = PlainFold::new(at(0.3), Side::Positive, direction).with_seed(Seed::Flaps {
            at: vec![lower_flap],
        });
        assert!(
            matches!(
                prove(&right_on_top, &Forward::Plain(blocked), &right_only, CAP),
                Err(Unproven::Refused(_))
            ),
            "{direction:?}"
        );
    }
}

/// A book fold of another flap on the same line lands another state: the
/// book fold must not prove it, nor the family explain it by the book fold
/// from its parent.
#[test]
fn a_book_fold_of_another_flap_is_not_accepted() {
    let mut checked = 0;
    for step in support::osf::frog_lily_plain_steps(FROG_LILY_STEPS) {
        if !is_book_fold(&step) {
            continue;
        }
        let original = Forward::Plain(step.fold.clone());
        let moved = step
            .parent
            .analyse_fold(&step.fold)
            .unwrap_or_else(|e| panic!("{}: {e:?}", step.label))
            .moving;
        let others = PlainFold {
            seed: Seed::All,
            ..step.fold.clone()
        };
        let offered = match step.parent.analyse_fold(&others) {
            Ok(analysis) => analysis.flaps,
            Err(refused) => refused
                .fixes
                .into_iter()
                .find_map(|fix| match fix {
                    oristudio_fold::Fix::PickFlap { flaps } => Some(flaps),
                    _ => None,
                })
                .unwrap_or_default(),
        };
        for flap in offered
            .iter()
            .filter(|f| f.faces.iter().any(|face| !moved.contains(face)))
        {
            let other = PlainFold {
                seed: Seed::Flaps {
                    at: vec![flap.witness],
                },
                ..step.fold.clone()
            };
            let Ok(landed) = step.parent.fold(&other) else {
                continue;
            };
            if same_form(&landed.state, &step.child, Mode::Search).is_ok() {
                continue;
            }
            assert!(
                prove(&step.parent, &original, &landed.state, CAP).is_err(),
                "{}: the book fold proves another flap's landing",
                step.label
            );
            for candidate in candidates(&landed.state) {
                assert!(
                    !(candidate.forward == original
                        && same_form(&candidate.parent, &step.parent, Mode::Search).is_ok()),
                    "{}: another flap's landing is explained by the book fold",
                    step.label
                );
            }
            checked += 1;
        }
    }
    eprintln!("book folds of another flap: {checked} landings checked");
    assert!(checked > 0, "{checked}");
}

#[test]
fn a_near_miss_line_is_not_accepted() {
    for step in rejection_steps() {
        let line = step.fold.line;
        for offset in [5e-6, 5e-5] {
            let mut near = step.fold.clone();
            near.line = Line::new(line.n, line.d + offset).unwrap_or(line);
            assert!(
                prove(&step.parent, &Forward::Plain(near), &step.child, CAP).is_err(),
                "{}: a line {offset} off proves the child",
                step.label
            );
        }
    }
}

/// A line moved or turned is another fold. (Moving the other side of a
/// fold of every layer is no corruption: it lands the same form turned
/// over.)
#[test]
fn a_corrupted_forward_fold_fails_the_proof() {
    for step in rejection_steps() {
        let line = step.fold.line;
        let mut moved = step.fold.clone();
        moved.line = Line::new(line.n, line.d + 0.05).unwrap_or(line);
        let mut turned = step.fold.clone();
        let (sin, cos) = 0.05f64.sin_cos();
        let n = [
            line.n[0] * cos - line.n[1] * sin,
            line.n[0] * sin + line.n[1] * cos,
        ];
        let foot = [line.n[0] * line.d, line.n[1] * line.d];
        turned.line = Line::new(n, n[0] * foot[0] + n[1] * foot[1]).unwrap_or(line);
        for corrupted in [moved, turned] {
            assert!(
                prove(&step.parent, &Forward::Plain(corrupted), &step.child, CAP).is_err(),
                "{}",
                step.label
            );
        }
        assert!(
            prove(
                &step.parent,
                &Forward::Plain(step.fold.clone()),
                &step.child,
                CAP
            )
            .is_ok(),
            "{}",
            step.label
        );
    }
}

#[test]
fn the_same_child_gives_the_same_candidates_in_the_same_order() {
    for step in support::plain_steps(10) {
        let (first, second) = (candidates(&step.child), candidates(&step.child));
        assert_eq!(first.len(), second.len(), "{}", step.label);
        for (a, b) in first.iter().zip(&second) {
            assert_eq!(a.forward, b.forward, "{}", step.label);
            assert_eq!(a.explains, b.explains, "{}", step.label);
            assert_eq!(
                FormKey::of(&a.parent),
                FormKey::of(&b.parent),
                "{}",
                step.label
            );
        }
    }
}
