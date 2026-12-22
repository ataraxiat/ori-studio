//! The undo and proof machinery every move family shares (spec 6.2 steps 2
//! to 4): signatures read from the engine's moves, rewrites that carry the
//! child's layers, and proofs that answer every question a move asks.

use std::collections::BTreeMap;

use oristudio_fold::random::{self, Rng};
use oristudio_fold::{
    CollapseCrease, CollapseTo, CompletionLimits, CreasePatternInput, Direction, ImportKind,
    ImportSegment, ImportSpace, ImportTarget, ImportedPattern, Letter, ReverseChoices, Seed, Side,
    SinkChoices, SinkFold, SinkKind, StartSide, State, TuckChoices, VertexChoices, VertexId,
};
use oristudio_geometry::Line;
use oristudio_sequence::equality::{Mode, same_form};
use oristudio_sequence::prove::{Forward, Unproven, prove};
use oristudio_sequence::rewrite::rewrite;
use oristudio_sequence::signature::{examples, undo};

mod support;

const CAP: usize = 16;

#[test]
fn a_plain_folds_signature_adds_unfolds_or_refolds_and_never_reverses() {
    let mut shapes: BTreeMap<(bool, bool, bool), usize> = BTreeMap::new();
    for step in support::plain_steps(60) {
        let folded = step
            .parent
            .fold(&step.fold)
            .unwrap_or_else(|e| panic!("{e}"));
        let [example] = examples(&step.parent, &Forward::Plain(step.fold.clone()), CAP)
            .unwrap_or_else(|e| panic!("{}: {e}", step.label))
            .try_into()
            .unwrap_or_else(|_| panic!("{}: a plain fold lands once", step.label));
        let (diff, report) = (&example.diff, &folded.report);
        assert!(diff.reversed.is_empty(), "{}: {diff:?}", step.label);
        let sorted = |mut ids: Vec<_>| {
            ids.sort();
            ids
        };
        assert_eq!(
            sorted(diff.unfolded.clone()),
            sorted(report.unfolded.clone()),
            "{}",
            step.label
        );
        assert_eq!(diff.refolded.len(), report.refolded.len(), "{}", step.label);
        assert!(
            diff.added.iter().all(|id| report.created.contains(id)),
            "{}: added {:?}, created {:?}",
            step.label,
            diff.added,
            report.created
        );
        assert_eq!(
            example.undo.len(),
            diff.added.len() + diff.unfolded.len() + diff.refolded.len(),
            "{}",
            step.label
        );
        let shape = (
            !diff.added.is_empty(),
            !diff.unfolded.is_empty(),
            !diff.refolded.is_empty(),
        );
        *shapes.entry(shape).or_default() += 1;
    }
    eprintln!("plain fold signatures (added, unfolded, refolded): {shapes:?}");
    assert!(shapes.len() >= 3, "{shapes:?}");
}

#[test]
fn undoing_a_plain_fold_by_its_signature_rewrites_to_its_parent() {
    let (mut steps, mut partial, mut moved) = (0, 0, 0);
    for step in support::plain_steps(60) {
        let changes = undo(&step.parent, &step.child);
        let rewritten = rewrite(&step.child, &changes, CAP, &CompletionLimits::default())
            .unwrap_or_else(|e| panic!("{}: {e}", step.label));
        assert!(
            rewritten
                .parents
                .iter()
                .any(|p| same_form(p, &step.parent, Mode::Search).is_ok()),
            "{}: the parent is not among {} candidates",
            step.label,
            rewritten.parents.len()
        );
        steps += 1;
        // Some pairs carried and some left out: the completion takes a
        // partial list of the child's pairs.
        partial += usize::from(rewritten.carried > 0 && rewritten.apart > 0);
        moved += usize::from(rewritten.moved > 0);
    }
    eprintln!(
        "{steps} plain folds undone; {partial} from a partial carried list; {moved} with pairs the move turned"
    );
    assert!(steps > 150 && partial > 0 && moved > 0);
}

/// A turned letter frees the order across the crease: its two faces are no
/// longer one rigid piece, so their pair is left to the completion. The
/// kite's first flap, its crease turned to a mountain, lies on the other
/// side of the paper it covered.
#[test]
fn a_turned_crease_frees_the_pair_across_it() {
    let kite = support::classics()
        .into_iter()
        .find(|c| c.name == "kite-base")
        .expect("kite-base");
    let child = &kite.path[2];
    let reversed = CollapseCrease {
        a: [0.0, 0.0],
        b: [1.0, std::f64::consts::SQRT_2 - 1.0],
        to: CollapseTo::Mountain,
        angle: None,
    };
    let rewritten = rewrite(child, &[reversed], CAP, &CompletionLimits::default())
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(rewritten.moved > 0, "no pair left to the completion");
    let flap = [0.9, 0.1];
    let depth = |state: &State| {
        let face = state.face_at(flap)?;
        let stack = state.stack_at(state.resolve_point(flap)?)?;
        Some((stack.iter().position(|&f| f == face)?, stack.len()))
    };
    let (before, layers) = depth(child).unwrap_or_else(|| panic!("no flap"));
    assert!(layers > 1);
    assert!(!rewritten.parents.is_empty());
    for parent in &rewritten.parents {
        let (after, _) = depth(parent).unwrap_or_else(|| panic!("no flap"));
        assert_eq!(after, layers - 1 - before, "the flap stays on its side");
    }
}

/// A random compound move of `state` drawn by `oristudio_fold::random`.
fn draw(kind: usize, state: &State, rng: &mut Rng) -> Option<Forward> {
    match kind {
        0 => random::reverse_fold(state, rng, 0.5)
            .map(|op| Forward::Reverse(op, ReverseChoices::default())),
        1 => random::crimp_fold(state, rng, 0.5)
            .map(|op| Forward::Crimp(op, ReverseChoices::default())),
        2 => random::tuck_fold(state, rng).map(|op| Forward::Tuck(op, TuckChoices::default())),
        _ => random::squash(state, rng).map(|op| Forward::Squash(op, VertexChoices::default())),
    }
}

fn corrupted(forward: &Forward) -> Forward {
    let shift = |line: &Line| Line::new(line.n, line.d + 0.03).unwrap_or(*line);
    match forward.clone() {
        Forward::Reverse(mut op, c) => {
            op.line = shift(&op.line);
            Forward::Reverse(op, c)
        }
        Forward::Crimp(mut op, c) => {
            op.first = shift(&op.first);
            op.second = shift(&op.second);
            Forward::Crimp(op, c)
        }
        Forward::Tuck(mut op, c) => {
            op.line = shift(&op.line);
            Forward::Tuck(op, c)
        }
        // A squash names its flap by a point on it, so moving the point
        // names the same move; the other direction is another move.
        Forward::Squash(mut op, c) => {
            op.direction = match op.direction {
                Direction::Valley => Direction::Mountain,
                Direction::Mountain => Direction::Valley,
            };
            Forward::Squash(op, c)
        }
        other => other,
    }
}

/// Every landing of a drawn compound move is proven, the proof's stored
/// choices replay to exactly that landing, and the move corrupted (its line
/// moved, or a squash's direction turned) does not prove it.
#[test]
fn compound_moves_are_proven_through_every_question_they_ask() {
    let names = ["reverse", "crimp", "tuck", "squash"];
    let mut landed = [0usize; 4];
    let mut asked = [0usize; 4];
    let mut refused = 0;
    for seed in 0..80u64 {
        let mut rng = Rng::new(seed);
        let Ok(start) = random::folded(&mut rng) else {
            continue;
        };
        for kind in 0..4 {
            let Some(forward) = draw(kind, &start, &mut rng) else {
                continue;
            };
            let Ok(landings) = forward.landings(&start, CAP) else {
                continue;
            };
            asked[kind] += usize::from(landings.len() > 1);
            for (stored, child) in &landings {
                landed[kind] += 1;
                let proven = prove(&start, &forward, child, CAP)
                    .unwrap_or_else(|e| panic!("{} seed {seed}: {e}", names[kind]));
                assert_eq!(same_form(&proven.state, child, Mode::Search), Ok(()));
                let replayed = stored
                    .landings(&start, CAP)
                    .unwrap_or_else(|e| panic!("{} seed {seed}: replay {e}", names[kind]));
                assert_eq!(
                    replayed.len(),
                    1,
                    "{} seed {seed}: the stored choices name one landing",
                    names[kind]
                );
                assert_eq!(
                    same_form(&replayed[0].1, child, Mode::Replay { allowed: &[] }),
                    Ok(()),
                    "{} seed {seed}",
                    names[kind]
                );
                if prove(&start, &corrupted(&forward), child, CAP).is_ok() {
                    panic!(
                        "{} seed {seed}: a corrupted move proves the landing",
                        names[kind]
                    );
                }
                refused += 1;
            }
        }
    }
    eprintln!("landed {landed:?}, asked a question {asked:?}, {refused} corrupted moves refused");
    assert!(landed.iter().all(|&n| n > 0), "{landed:?}");
    assert!(asked.iter().sum::<usize>() > 0, "no move asked a question");
}

/// The preliminary base from `tests/fixtures/fold-samples`, its precreases
/// read as flat creases remembering their letter.
fn preliminary() -> State {
    let path = support::repo_root().join("tests/fixtures/fold-samples/preliminary-base.fold");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let fold: serde_json::Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}"));
    let points: Vec<[f64; 2]> =
        serde_json::from_value(fold["vertices_coords"].clone()).unwrap_or_else(|e| panic!("{e}"));
    let edges: Vec<[usize; 2]> =
        serde_json::from_value(fold["edges_vertices"].clone()).unwrap_or_else(|e| panic!("{e}"));
    let letters: Vec<String> =
        serde_json::from_value(fold["edges_assignment"].clone()).unwrap_or_else(|e| panic!("{e}"));
    let segments = edges
        .iter()
        .zip(&letters)
        .map(|(&[a, b], letter)| ImportSegment {
            from: points[a],
            to: points[b],
            kind: match letter.as_str() {
                "B" => ImportKind::Border,
                "M" => ImportKind::Mountain,
                "V" => ImportKind::Valley,
                _ => ImportKind::Unassigned {
                    hint: Some(Letter::Valley),
                },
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
    assert!(completions.is_unique());
    let order = completions
        .order(&vec![0; completions.components().len()])
        .unwrap_or_else(|| panic!("no order"));
    pattern.state(order).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn a_closed_sink_is_proven_through_each_pocket() {
    let base = preliminary();
    let image = |at: [f64; 2]| {
        let v = base
            .vertices()
            .iter()
            .position(|p| (p[0] - at[0]).hypot(p[1] - at[1]) < 1e-12)
            .unwrap_or_else(|| panic!("no vertex at {at:?}"));
        base.vertex_image(VertexId(v as u32))
            .unwrap_or_else(|| panic!("no image"))
    };
    let (tip, foot) = (image([0.5, 0.5]), image([0.0, 0.0]));
    let at = [
        tip[0] + 0.3 * (foot[0] - tip[0]),
        tip[1] + 0.3 * (foot[1] - tip[1]),
    ];
    let n = [foot[0] - tip[0], foot[1] - tip[1]];
    let line = Line::new(n, n[0] * at[0] + n[1] * at[1]).unwrap_or_else(|| panic!("no line"));
    let side = Side::of_point(&line, tip).unwrap_or_else(|| panic!("no side"));
    let forward = Forward::Sink(
        SinkFold {
            line,
            side,
            anchor: Seed::All,
            kind: SinkKind::Closed,
        },
        SinkChoices::default(),
    );
    let landings = forward
        .landings(&base, CAP)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(landings.len(), 2, "one landing per pocket");
    assert!(same_form(&landings[0].1, &landings[1].1, Mode::Search).is_err());
    for (stored, child) in &landings {
        let Forward::Sink(
            _,
            SinkChoices {
                pocket: Some(_), ..
            },
        ) = stored
        else {
            panic!("the proof stores no pocket: {stored:?}");
        };
        let proven = prove(&base, &forward, child, CAP).unwrap_or_else(|e| panic!("{e}"));
        let replayed = proven
            .forward
            .landings(&base, CAP)
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(replayed.len(), 1);
        assert_eq!(same_form(&replayed[0].1, child, Mode::Search), Ok(()));
    }
}

#[test]
fn a_refused_move_is_unproven_with_the_engines_code() {
    let book = support::fold(
        &support::square(),
        support::line([1.0, 0.0], 0.5),
        Side::Positive,
        Direction::Valley,
    );
    let everything = Forward::Plain(oristudio_fold::PlainFold::new(
        support::line([1.0, 0.0], 0.5),
        Side::Negative,
        Direction::Valley,
    ));
    assert!(matches!(
        prove(&book, &everything, &book, CAP),
        Err(Unproven::Refused(code)) if !code.is_empty()
    ));
}

/// `rewrite` refuses a change set that leaves a vertex unable to fold flat
/// before it asks the engine's Collapse. Over random changes to the classic
/// and random plain-fold states, every set it refuses so the Collapse
/// refuses for the same reason, and every set the Collapse derives it lets
/// through.
#[test]
fn a_change_set_refused_before_the_collapse_is_one_the_collapse_refuses() {
    use oristudio_fold::{CollapseError, CollapseNamed, CollapseRefusal, Collapsing};
    use oristudio_sequence::rewrite::not_flat_at;
    let mut states: Vec<State> = support::classics()
        .into_iter()
        .flat_map(|c| c.path)
        .collect();
    states.extend(support::plain_steps(20).into_iter().map(|s| s.child));
    let (mut early, mut late, mut derived) = (0, 0, 0);
    let mut rng = Rng::new(7);
    for state in &states {
        let folded: Vec<[[f64; 2]; 2]> = state
            .creases()
            .iter()
            .filter(|c| c.kind.is_folded())
            .map(|c| c.vertices.map(|v| state.vertices()[v.0 as usize]))
            .collect();
        if folded.is_empty() {
            continue;
        }
        for _ in 0..20 {
            let mut changes: Vec<CollapseCrease> = Vec::new();
            for _ in 0..1 + rng.below(4) {
                let [a, b] = folded[rng.below(folded.len())];
                if changes.iter().any(|c| c.a == a && c.b == b) {
                    continue;
                }
                let to = [CollapseTo::Open, CollapseTo::Mountain, CollapseTo::Valley][rng.below(3)];
                changes.push(CollapseCrease {
                    a,
                    b,
                    to,
                    angle: None,
                });
            }
            let collapsed = Collapsing::new(state, &CollapseNamed::existing(&changes));
            let not_flat = matches!(
                collapsed,
                Err(CollapseError::Refused(
                    CollapseRefusal::NotFlatAtVertex { .. }
                ))
            );
            match not_flat_at(state, &changes) {
                Some(at) => {
                    early += 1;
                    assert!(
                        not_flat,
                        "refused at {at:?}, but the Collapse gives {collapsed:?}"
                    );
                }
                None if not_flat => late += 1,
                None => derived += usize::from(collapsed.is_ok()),
            }
        }
    }
    eprintln!("{early} refused before the Collapse, {late} only by it, {derived} derived");
    assert!(early > 0 && derived > 0, "both answers are seen");
}
