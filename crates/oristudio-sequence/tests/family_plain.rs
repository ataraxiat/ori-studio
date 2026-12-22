//! Family 1, valley and mountain folds (spec 8.2 Phase 2): round trip,
//! rejection and determinism.

use oristudio_fold::anchor::SheetSegment;
use oristudio_fold::{
    Direction, ImportTarget, ImportedPattern, PlainFold, Seed, Side, StartSide, State,
};
use oristudio_geometry::{Line, TOL};
use oristudio_sequence::equality::{FormKey, Mode, same_form};
use oristudio_sequence::family::Candidate;
use oristudio_sequence::family::plain::candidates;
use oristudio_sequence::fold_input::read_fold;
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
        let found = candidates(&step.child, &[]);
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
        .filter(|step| !has_parent(&candidates(&step.child, &[]), &step.parent))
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
        for candidate in candidates(&landed.state, &[]) {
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
            for candidate in candidates(&landed.state, &[]) {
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
        let (first, second) = (candidates(&step.child, &[]), candidates(&step.child, &[]));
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

/// The authored frog-lily order ([`oristudio_sequence::corpus`] knows it as
/// order 5861 of the import that reads `F` as hinted flat creases): its
/// choice in the harness's import, which reads `F` as auxiliary lines.
const AUTHORED_CHOICE: [usize; 2] = [71, 65];

/// The authored lily, from the frog base (step 29) to the finished form,
/// as the harness has it: its finished form read from the crease pattern,
/// with no crease along the pattern's `F` lines, and those lines.
struct Lily {
    finished: State,
    flat: Vec<SheetSegment>,
    /// `frog-lily.osf`'s states, the blank sheet first.
    authored: Vec<State>,
    /// The steps after the frog base that are folds, not turn-overs.
    folds: Vec<usize>,
}

fn lily() -> Lily {
    let root = support::repo_root().join("tests/fixtures/cp-instructions");
    let text = std::fs::read_to_string(root.join("frog-lily.fold")).expect("frog-lily.fold");
    let pattern = read_fold(&text).expect("a FOLD pattern");
    let imported = ImportedPattern::new(
        &pattern.input,
        ImportTarget::Empty {
            start: StartSide::Front,
        },
    )
    .expect("imports");
    let completions = imported.complete(&Default::default()).expect("completes");
    let order = completions
        .order(&AUTHORED_CHOICE)
        .expect("the authored choice");
    let finished = imported.state(order).expect("a state");
    let osf: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("frog-lily.osf")).expect("osf"))
            .expect("osf JSON");
    let stored = support::osf::steps(&osf);
    let (_, authored) = support::osf::plan_ops(&support::square(), stored);
    let last = authored.len() - 1;
    assert!(
        same_form(&finished, &authored[last], Mode::Search).is_ok(),
        "the authored choice is the authored form"
    );
    assert_eq!(
        finished.crease_counts().flat,
        0,
        "no crease along the F lines"
    );
    let folds = (30..=last)
        .filter(|&i| stored[i - 1]["op"]["kind"].as_str() != Some("turn"))
        .collect();
    Lily {
        finished,
        flat: pattern.flat_lines,
        authored,
        folds,
    }
}

/// Undo the lily's last `folds` folds from the finished form, last first,
/// with `flat` the lines an undo may crease: each child, its candidates,
/// and the authored parent's index among them, until a parent is missing.
fn walk_back(
    lily: &Lily,
    flat: &[SheetSegment],
    folds: usize,
) -> Vec<(usize, State, Vec<Candidate>, Option<usize>)> {
    let mut child = lily.finished.clone();
    let mut walked = Vec::new();
    for &step in lily.folds.iter().rev().take(folds) {
        let found = candidates(&child, flat);
        let at = found
            .iter()
            .position(|c| same_form(&c.parent, &lily.authored[step - 1], Mode::Search).is_ok());
        let next = at.map(|k| found[k].parent.clone());
        walked.push((step, child, found, at));
        match next {
            Some(parent) => child = parent,
            None => break,
        }
    }
    walked
}

fn segments(state: &State) -> Vec<SheetSegment> {
    state
        .creases()
        .iter()
        .map(|c| {
            let [a, b] = c.vertices.map(|v| state.vertices()[v.0 as usize]);
            SheetSegment::new(a, b)
        })
        .collect()
}

/// Whether the union of `lines` covers all of `segment`.
fn covered(segment: &SheetSegment, lines: &[SheetSegment]) -> bool {
    let Some(line) = Line::from_points(segment.a, segment.b) else {
        return false;
    };
    let (ta, tb) = (line.parameter(segment.a), line.parameter(segment.b));
    let mut spans: Vec<(f64, f64)> = lines
        .iter()
        .filter(|l| line.distance_to_point(l.a) <= TOL && line.distance_to_point(l.b) <= TOL)
        .map(|l| {
            let (x, y) = (line.parameter(l.a), line.parameter(l.b));
            (x.min(y), x.max(y))
        })
        .collect();
    spans.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut reach = ta.min(tb);
    for (x, y) in spans {
        if x > reach + TOL {
            break;
        }
        reach = reach.max(y);
    }
    reach >= ta.max(tb) - TOL
}

/// Plan decisions 18 and 31: the finished form read from the crease pattern
/// has no crease along its `F` lines, so the lily's undos that refold
/// paper along them create creases there. With the pattern's `F` lines,
/// every fold of the authored lily is undone to its parent, from the
/// finished form back to the frog base.
#[test]
fn the_frog_lily_lily_is_undone_from_the_pattern_form_with_its_flat_lines() {
    let lily = lily();
    let walked = walk_back(&lily, &lily.flat, lily.folds.len());
    let missed: Vec<String> = walked
        .iter()
        .filter(|(_, _, _, at)| at.is_none())
        .map(|(step, _, found, _)| format!("step {step} ({} candidates)", found.len()))
        .collect();
    eprintln!(
        "lily round trip from the pattern form: {} of {} folds undone",
        walked.iter().filter(|w| w.3.is_some()).count(),
        lily.folds.len()
    );
    assert!(missed.is_empty(), "parents not found: {missed:#?}");
    assert_eq!(walked.len(), lily.folds.len());
}

/// An undo may crease paper only along the pattern's `F` lines, the whole
/// crease along them: with no lines, or with each line cut to its first
/// half, the lily's second-last fold is not undone to its parent, since
/// the undo creases along the second half.
#[test]
fn an_undo_that_creases_off_the_flat_lines_is_refused() {
    let lily = lily();
    let walked = walk_back(&lily, &lily.flat, 2);
    let Some((step, child, _, Some(_))) = walked.get(1) else {
        panic!("the second-last fold is undone with the F lines");
    };
    let halves: Vec<SheetSegment> = lily
        .flat
        .iter()
        .map(|s| SheetSegment::new(s.a, s.at(0.5)))
        .collect();
    for (name, flat) in [("no lines", Vec::new()), ("half lines", halves)] {
        let found = candidates(child, &flat);
        assert!(
            !found
                .iter()
                .any(|c| same_form(&c.parent, &lily.authored[step - 1], Mode::Search).is_ok()),
            "step {step} is undone with {name}"
        );
    }
}

/// Whatever an undo creases, the pattern has: every crease of every
/// candidate parent along the lily lies along the child's creases or the
/// pattern's `F` lines.
#[test]
fn an_undo_never_creates_a_crease_the_pattern_lacks() {
    let lily = lily();
    let mut checked = 0;
    for (step, child, found, _) in walk_back(&lily, &lily.flat, lily.folds.len()) {
        let mut allowed = segments(&child);
        allowed.extend_from_slice(&lily.flat);
        for candidate in &found {
            for segment in segments(&candidate.parent) {
                assert!(
                    covered(&segment, &allowed),
                    "step {step}: a parent creases {segment:?}, which the pattern lacks"
                );
            }
            checked += 1;
        }
    }
    eprintln!("lily undos checked for creases the pattern lacks: {checked}");
    assert!(checked > 100, "{checked}");
}
