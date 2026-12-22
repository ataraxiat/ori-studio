//! Family 2, inside and outside reverse folds (spec 8.2 Phase 2): the
//! signature read from the engine's forward moves, round trip, rejection
//! and determinism.
//!
//! The examples come from three sources: `oristudio_fold::random`'s drawn
//! reverse folds (both kinds, every landing, and a second reverse fold
//! drawn on each landing); the crane by Ida's route
//! (`crates/oristudio-fold/tests/ida`), whose bird base takes six inside
//! reverses and whose neck and tail two more; and the crane's neck, tail
//! and head as `tests/fixtures/fold-crane/crane-on-bird-base.json` stores
//! them, on the bird base imported from Beloch's crease pattern.

#[path = "../../oristudio-fold/tests/ida/mod.rs"]
mod ida;
mod support;

use std::collections::BTreeMap;

use oristudio_fold::random::{self, Rng};
use oristudio_fold::{
    CollapseCrease, CollapseTo, CompletionLimits, CompoundRefused, Crease, CreaseKind,
    CreasePatternInput, Direction, EdgeId, Fix, ImportKind, ImportSegment, ImportSpace,
    ImportTarget, ImportedPattern, Isometry, Letter, PlainFold, ReverseChoices, ReverseFold,
    ReverseKind, ReverseOutcome, Seed, Sheet, Side, StartSide, State, StoredOpening, VertexId,
};
use oristudio_geometry::Line;
use oristudio_sequence::equality::{FormKey, Mode, same_form, same_layers_of};
use oristudio_sequence::family::reverse::{attempts, may_land};
use oristudio_sequence::family::{Candidate, Family};
use oristudio_sequence::plan::MoveFamily;
use oristudio_sequence::prove::{Forward, Unproven, prove};
use oristudio_sequence::rewrite::rewrite;
use oristudio_sequence::signature::undo;
use serde_json::Value;

const CAP: usize = 8;
const RANDOM_SEEDS: u64 = 40;

/// One reverse fold that landed: the state it folded, the fold with the
/// choices that replay it, and the state it landed.
struct ReverseStep {
    source: &'static str,
    label: String,
    parent: State,
    op: ReverseFold,
    choices: ReverseChoices,
    child: State,
}

impl ReverseStep {
    fn forward(&self) -> Forward {
        Forward::Reverse(self.op.clone(), self.choices.clone())
    }
}

/// Every landing of `op` from `parent`, each a step.
fn landings(
    source: &'static str,
    label: &str,
    parent: &State,
    op: ReverseFold,
) -> Vec<ReverseStep> {
    Forward::Reverse(op, ReverseChoices::default())
        .landings(parent, CAP)
        .unwrap_or_default()
        .into_iter()
        .enumerate()
        .filter_map(|(k, (stored, child))| match stored {
            Forward::Reverse(op, choices) => Some(ReverseStep {
                source,
                label: format!("{label}.{k} {:?}", op.kind),
                parent: parent.clone(),
                op,
                choices,
                child,
            }),
            _ => None,
        })
        .collect()
}

/// Drawn reverse folds of random folded states, each kind, and a second one
/// drawn on each state the first lands.
fn random_steps(seeds: u64) -> Vec<ReverseStep> {
    let mut steps = Vec::new();
    for seed in 0..seeds {
        let mut rng = Rng::new(seed);
        let Ok(start) = random::folded(&mut rng) else {
            continue;
        };
        let Some(drawn) = random::reverse_fold(&start, &mut rng, 0.5) else {
            continue;
        };
        for kind in [ReverseKind::Inside, ReverseKind::Outside] {
            let op = ReverseFold {
                kind,
                ..drawn.clone()
            };
            let first = landings("random", &format!("random {seed}"), &start, op);
            let Some(next) = first.first().map(|s| s.child.clone()) else {
                continue;
            };
            steps.extend(first);
            if let Some(again) = random::reverse_fold(&next, &mut rng, 0.5) {
                let op = ReverseFold { kind, ..again };
                steps.extend(landings(
                    "random",
                    &format!("random {seed} again"),
                    &next,
                    op,
                ));
            }
        }
    }
    steps
}

/// The crane's reverse folds by Ida's route from the square.
fn crane_steps() -> Vec<ReverseStep> {
    let square = State::flat(Sheet::square(), StartSide::Front).unwrap_or_else(|e| panic!("{e}"));
    let mut sequence = ida::Sequence::new(square, Isometry::IDENTITY);
    sequence.bird_base();
    sequence.neck_and_tail();
    sequence
        .steps
        .iter()
        .filter_map(|step| match &step.op {
            ida::Op::Reverse(op, choices) => Some(ReverseStep {
                source: "crane",
                label: format!("crane {}", step.name),
                parent: step.parent.clone(),
                op: op.clone(),
                choices: choices.clone(),
                child: step.state.clone(),
            }),
            ida::Op::Fold(_) => None,
        })
        .collect()
}

fn json(path: &str) -> Value {
    let path = support::repo_root().join(path);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn number(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("not a number: {v}"))
}

fn point(v: &Value) -> [f64; 2] {
    [number(&v[0]), number(&v[1])]
}

/// The bird base as `crane.rs` imports it for the fixture: Beloch's crease
/// pattern after a flat square, its flat creases read as guides.
fn imported_bird_base() -> State {
    let fold = json("tests/fixtures/beloch/bird-base-petal.fold");
    let points: Vec<[f64; 2]> = fold["vertices_coords"]
        .as_array()
        .unwrap_or_else(|| panic!("no vertices"))
        .iter()
        .map(point)
        .collect();
    let segments = fold["edges_vertices"]
        .as_array()
        .unwrap_or_else(|| panic!("no edges"))
        .iter()
        .zip(
            fold["edges_assignment"]
                .as_array()
                .unwrap_or_else(|| panic!("no assignments")),
        )
        .map(|(edge, letter)| ImportSegment {
            from: points[edge[0].as_u64().unwrap_or_default() as usize],
            to: points[edge[1].as_u64().unwrap_or_default() as usize],
            kind: match letter.as_str() {
                Some("B") => ImportKind::Border,
                Some("M") => ImportKind::Mountain,
                Some("V") => ImportKind::Valley,
                _ => ImportKind::Aux,
            },
        })
        .collect();
    let input = CreasePatternInput {
        space: ImportSpace::Sheet,
        segments,
    };
    let flat = State::flat(Sheet::square(), StartSide::Front).unwrap_or_else(|e| panic!("{e}"));
    let pattern =
        ImportedPattern::new(&input, ImportTarget::After(&flat)).unwrap_or_else(|e| panic!("{e}"));
    let orders = pattern
        .complete(&CompletionLimits::default())
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(orders.is_unique(), "the bird base has one order");
    let order = orders
        .order(&vec![0; orders.components().len()])
        .unwrap_or_else(|| panic!("no order"));
    pattern.state(order).unwrap_or_else(|e| panic!("{e}"))
}

/// The reverse folds of `crane-on-bird-base.json`, replayed step by step on
/// the imported bird base.
fn crane_fixture_steps() -> Vec<ReverseStep> {
    let fixture = json("tests/fixtures/fold-crane/crane-on-bird-base.json");
    let mut state = imported_bird_base();
    let mut steps = Vec::new();
    for step in fixture["steps"]
        .as_array()
        .unwrap_or_else(|| panic!("no steps"))
    {
        let name = step["name"].as_str().unwrap_or_default();
        let op = &step["op"];
        let line = Line::new(
            point(&op["line"]["line"]["n"]),
            number(&op["line"]["line"]["d"]),
        )
        .unwrap_or_else(|| panic!("{name}: no line"));
        let side = match op["side"].as_str() {
            Some("positive") => Side::Positive,
            _ => Side::Negative,
        };
        let seed = match op["seed"]["scope"].as_str() {
            Some("depth") => Seed::Depth {
                at: point(&op["seed"]["at"]),
                layers: op["seed"]["layers"].as_u64().unwrap_or_default() as usize,
            },
            Some("flaps") => Seed::Flaps {
                at: op["seed"]["at"]
                    .as_array()
                    .unwrap_or_else(|| panic!("{name}: no flaps"))
                    .iter()
                    .map(point)
                    .collect(),
            },
            _ => Seed::All,
        };
        let next = match op["kind"].as_str() {
            Some(kind @ ("valley" | "mountain")) => {
                let direction = if kind == "valley" {
                    Direction::Valley
                } else {
                    Direction::Mountain
                };
                state
                    .fold(&PlainFold::new(line, side, direction).with_seed(seed))
                    .unwrap_or_else(|e| panic!("{name}: {e}"))
                    .state
            }
            Some(kind) => {
                let op = ReverseFold {
                    line,
                    side,
                    anchor: seed,
                    kind: if kind == "inside-reverse" {
                        ReverseKind::Inside
                    } else {
                        ReverseKind::Outside
                    },
                };
                let openings: Vec<StoredOpening> =
                    serde_json::from_value(step["choices"]["opening"].clone()).unwrap_or_default();
                let choices = ReverseChoices {
                    openings,
                    order: None,
                };
                let Ok(ReverseOutcome::Landed(folded)) = state.reverse_fold(&op, &choices) else {
                    panic!("{name}: does not land");
                };
                steps.push(ReverseStep {
                    source: "crane fixture",
                    label: format!("crane fixture {name}"),
                    parent: state.clone(),
                    op,
                    choices: folded.report.stored.clone(),
                    child: folded.state.clone(),
                });
                folded.state
            }
            None => panic!("{name}: no kind"),
        };
        assert_eq!(
            next.faces().len() as u64,
            step["faces"].as_u64().unwrap_or_default(),
            "{name}"
        );
        state = next;
    }
    steps
}

fn all_steps() -> Vec<ReverseStep> {
    let mut steps = crane_steps();
    steps.extend(crane_fixture_steps());
    steps.extend(random_steps(RANDOM_SEEDS));
    steps
}

fn reverse_candidates(child: &State) -> Vec<Candidate> {
    Family::Reverse.candidates(child, &[])
}

fn has_parent(found: &[Candidate], parent: &State) -> bool {
    found
        .iter()
        .any(|c| same_form(&c.parent, parent, Mode::Search).is_ok())
}

fn tally(counts: &mut BTreeMap<(String, String), usize>, step: &ReverseStep) {
    *counts
        .entry((step.source.to_string(), format!("{:?}", step.op.kind)))
        .or_default() += 1;
}

/// What the engine's reverse folds do to the creases, read off every
/// example: the added creases lie on ℓ, the turned ones on one line of the
/// child, nothing unfolds or refolds, the diff's turned creases are the
/// report's, and undoing the diff rewrites the child to its parent.
#[test]
fn a_reverse_folds_signature_adds_on_its_line_and_turns_one_spine() {
    let mut counts = BTreeMap::new();
    let mut turned: BTreeMap<usize, usize> = BTreeMap::new();
    for step in all_steps() {
        let Ok(ReverseOutcome::Landed(folded)) = step.parent.reverse_fold(&step.op, &step.choices)
        else {
            panic!("{}: the stored choices do not land", step.label);
        };
        let (child, report) = (&step.child, &folded.report);
        let diff = step.parent.crease_diff(child);
        let on = |line: &Line, ids: &[EdgeId]| {
            ids.iter()
                .all(|&id| child.crease_line(id).is_some_and(|l| l.approx_eq(line)))
        };
        assert!(!diff.added.is_empty(), "{}: {diff:?}", step.label);
        assert!(
            on(&step.op.line, &diff.added),
            "{}: added off ℓ",
            step.label
        );
        let spine = diff
            .reversed
            .first()
            .and_then(|&id| child.crease_line(id))
            .unwrap_or_else(|| panic!("{}: nothing turned", step.label));
        assert!(
            on(&spine, &diff.reversed),
            "{}: turned off one line",
            step.label
        );
        assert!(
            diff.unfolded.is_empty() && diff.refolded.is_empty(),
            "{}: {diff:?}",
            step.label
        );
        let sorted = |mut ids: Vec<EdgeId>| {
            ids.sort();
            ids
        };
        assert_eq!(
            sorted(diff.reversed.clone()),
            sorted(report.fold.reversed.clone()),
            "{}",
            step.label
        );
        assert!(
            diff.added.iter().all(|id| report.fold.created.contains(id)),
            "{}",
            step.label
        );
        let parents = rewrite(
            child,
            &undo(&step.parent, child),
            CAP,
            &CompletionLimits::default(),
        )
        .unwrap_or_else(|e| panic!("{}: {e}", step.label))
        .parents;
        assert!(
            parents
                .iter()
                .any(|p| same_form(p, &step.parent, Mode::Search).is_ok()),
            "{}: the signature's undo misses the parent",
            step.label
        );
        *turned.entry(diff.reversed.len()).or_default() += 1;
        tally(&mut counts, &step);
    }
    eprintln!("reverse fold signatures by (source, kind): {counts:?}; creases turned: {turned:?}");
    assert!(counts.keys().any(|(_, kind)| kind == "Outside"));
}

#[test]
fn every_reverse_fold_is_undone_to_its_parent() {
    let mut counts = BTreeMap::new();
    let mut kinds = BTreeMap::new();
    let mut missed = Vec::new();
    for step in all_steps() {
        let found = reverse_candidates(&step.child);
        match found
            .iter()
            .find(|c| same_form(&c.parent, &step.parent, Mode::Search).is_ok())
        {
            Some(candidate) => {
                *kinds
                    .entry((
                        format!("{:?}", step.op.kind),
                        format!("{:?}", candidate.family),
                    ))
                    .or_insert(0usize) += 1;
            }
            None => missed.push(format!("{} ({} candidates)", step.label, found.len())),
        }
        for candidate in &found {
            assert!(candidate.family.is_reverse(), "{}", step.label);
            assert!(
                !candidate.explains.is_empty(),
                "{}: explains nothing",
                step.label
            );
        }
        tally(&mut counts, &step);
    }
    eprintln!(
        "round trip by (source, kind): {counts:?}; found as (move, family): {kinds:?}; {} missed",
        missed.len()
    );
    assert!(missed.is_empty(), "parents not found: {missed:#?}");
}

/// The family skips a fold that [`may_land`] rules out, without asking the
/// engine. Over the round trips' children, the other kind's landings and
/// the parents with the spine left unturned, it never skips the fold that
/// made a child, and every fold it skips the engine refuses or lands
/// elsewhere: each landing orders the faces outside the tip as the parent
/// does, which the child does not.
#[test]
fn every_fold_the_family_skips_is_refused_or_lands_elsewhere() {
    let (mut skipped, mut kept, mut elsewhere) = (0usize, 0usize, 0usize);
    let mut codes: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut wrong = Vec::new();
    let mut check = |parent: &State, op: &ReverseFold, child: &State, label: &str| {
        if may_land(parent, op, child) {
            kept += 1;
            return;
        }
        skipped += 1;
        let forward = Forward::Reverse(op.clone(), ReverseChoices::default());
        match prove(parent, &forward, child, CAP) {
            Err(Unproven::Refused(code)) => *codes.entry(code).or_default() += 1,
            Err(Unproven::Differs { .. }) => {
                elsewhere += 1;
                let tip = parent
                    .analyse_reverse(op)
                    .map(|a| a.tip)
                    .unwrap_or_default();
                for (_, landed) in forward.landings(parent, CAP).unwrap_or_default() {
                    if same_layers_of(parent, &landed, |f| !tip.contains(&f)).is_err() {
                        wrong.push(format!("{label}: a landing reorders faces outside the tip"));
                    }
                }
            }
            Ok(_) => wrong.push(format!("{label}: skipped, and the engine proves it")),
        }
    };
    for step in all_steps() {
        assert!(
            may_land(&step.parent, &step.op, &step.child),
            "{}: the fold that made the child is skipped",
            step.label
        );
        for attempt in attempts(&step.child) {
            for op in &attempt.folds {
                check(&attempt.parent, op, &step.child, &step.label);
            }
        }
        let altered = Forward::Reverse(
            ReverseFold {
                kind: other(step.op.kind),
                ..step.op.clone()
            },
            ReverseChoices::default(),
        );
        for (_, landed) in altered.landings(&step.parent, CAP).unwrap_or_default() {
            for attempt in attempts(&landed) {
                for op in &attempt.folds {
                    check(&attempt.parent, op, &landed, &step.label);
                }
            }
        }
        let diff = step.parent.crease_diff(&step.child);
        let hinges: Vec<CollapseCrease> = step
            .child
            .creases()
            .iter()
            .filter(|c| diff.added.contains(&c.id))
            .map(|c| {
                let [a, b] = c.vertices.map(|v| step.child.vertices()[v.0 as usize]);
                CollapseCrease {
                    a,
                    b,
                    to: CollapseTo::Open,
                    angle: None,
                }
            })
            .collect();
        let (Some(on_line), Ok(rewritten)) = (
            hinges.first(),
            rewrite(&step.child, &hinges, CAP, &CompletionLimits::default()),
        ) else {
            continue;
        };
        for parent in &rewritten.parents {
            let (Some(a), Some(b)) = (
                parent.resolve_point(on_line.a),
                parent.resolve_point(on_line.b),
            ) else {
                continue;
            };
            let Some(line) = Line::from_points(a, b) else {
                continue;
            };
            for kind in [ReverseKind::Inside, ReverseKind::Outside] {
                for side in [Side::Positive, Side::Negative] {
                    let op = ReverseFold {
                        line,
                        side,
                        anchor: Seed::All,
                        kind,
                    };
                    check(parent, &op, &step.child, &step.label);
                }
            }
        }
    }
    eprintln!(
        "{skipped} folds skipped: refused as {codes:?}, {elsewhere} landed elsewhere; {kept} kept"
    );
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(skipped > 0, "some fold is skipped, so the test can see one");
}

fn other(kind: ReverseKind) -> ReverseKind {
    kind.other()
}

/// The other kind lands the hinges with the other letters. It must not
/// prove the child, nor the original fold the child the other kind lands,
/// nor the family explain that child by the original fold.
#[test]
fn the_other_kind_is_not_accepted() {
    let mut checked = 0;
    for step in all_steps() {
        let altered = ReverseFold {
            kind: other(step.op.kind),
            ..step.op.clone()
        };
        let altered = Forward::Reverse(altered, ReverseChoices::default());
        assert!(
            prove(&step.parent, &altered, &step.child, CAP).is_err(),
            "{}: the other kind proves the child",
            step.label
        );
        let Ok(landings) = altered.landings(&step.parent, CAP) else {
            continue;
        };
        for (_, landed) in landings {
            assert!(
                prove(&step.parent, &step.forward(), &landed, CAP).is_err(),
                "{}: the fold proves the other kind's child",
                step.label
            );
            for candidate in reverse_candidates(&landed) {
                assert!(
                    !(candidate.family == family(step.op.kind)
                        && same_form(&candidate.parent, &step.parent, Mode::Search).is_ok()),
                    "{}: the other kind's child is explained by this kind",
                    step.label
                );
            }
            checked += 1;
        }
    }
    eprintln!("other kind: {checked} landings checked");
    assert!(checked > 10, "{checked}");
}

fn family(kind: ReverseKind) -> MoveFamily {
    match kind {
        ReverseKind::Inside => MoveFamily::InsideReverse,
        ReverseKind::Outside => MoveFamily::OutsideReverse,
    }
}

/// The spine left with its letters from the child: the hinges opened
/// alone. No parent that rewrite gives is the true one, and the fold along
/// ℓ proves none of them.
#[test]
fn a_spine_with_its_turned_letters_is_not_accepted() {
    let (mut refused, mut parents) = (0, 0);
    for step in all_steps() {
        let diff = step.parent.crease_diff(&step.child);
        let hinges: Vec<CollapseCrease> = step
            .child
            .creases()
            .iter()
            .filter(|c| diff.added.contains(&c.id))
            .map(|c| {
                let [a, b] = c.vertices.map(|v| step.child.vertices()[v.0 as usize]);
                CollapseCrease {
                    a,
                    b,
                    to: CollapseTo::Open,
                    angle: None,
                }
            })
            .collect();
        let Ok(rewritten) = rewrite(&step.child, &hinges, CAP, &CompletionLimits::default()) else {
            refused += 1;
            continue;
        };
        let Some(on_line) = hinges.first().cloned() else {
            continue;
        };
        for parent in &rewritten.parents {
            assert!(
                same_form(parent, &step.parent, Mode::Search).is_err(),
                "{}",
                step.label
            );
            let (Some(a), Some(b)) = (
                parent.resolve_point(on_line.a),
                parent.resolve_point(on_line.b),
            ) else {
                continue;
            };
            let Some(line) = Line::from_points(a, b) else {
                continue;
            };
            for kind in [ReverseKind::Inside, ReverseKind::Outside] {
                for side in [Side::Positive, Side::Negative] {
                    let op = ReverseFold {
                        line,
                        side,
                        anchor: Seed::All,
                        kind,
                    };
                    assert!(
                        prove(
                            parent,
                            &Forward::Reverse(op, ReverseChoices::default()),
                            &step.child,
                            CAP
                        )
                        .is_err(),
                        "{}: proven with the spine's letters unturned",
                        step.label
                    );
                }
            }
            parents += 1;
        }
    }
    eprintln!("spine unturned: {refused} rewrites refused, {parents} parents not proven");
    assert!(refused + parents > 20);
}

/// Where three or more creases of the spine's line meet at one vertex, the
/// runs are split there, so the family may propose turning any of them. A
/// set that differs from the turned one only at such a vertex, the hinges
/// opened and that set turned back, gives no parent that is the true one,
/// and the fold along ℓ proves none of the parents it gives.
#[test]
fn a_spine_changed_where_three_creases_meet_is_not_accepted() {
    let (mut refused, mut parents) = (0, 0);
    for step in all_steps() {
        let child = &step.child;
        let diff = step.parent.crease_diff(child);
        let Some(spine) = diff.reversed.first().and_then(|&id| child.crease_line(id)) else {
            continue;
        };
        let on_line: Vec<&Crease> = child
            .creases()
            .iter()
            .filter(|c| c.kind.is_folded())
            .filter(|c| child.crease_line(c.id).is_some_and(|l| l.approx_eq(&spine)))
            .collect();
        let mut meets: BTreeMap<VertexId, Vec<EdgeId>> = BTreeMap::new();
        for crease in &on_line {
            for v in crease.vertices {
                meets.entry(v).or_default().push(crease.id);
            }
        }
        let change = |id: &EdgeId, to: Option<CollapseTo>| {
            let crease = child.creases().iter().find(|c| c.id == *id)?;
            let [a, b] = crease.vertices.map(|v| child.vertices()[v.0 as usize]);
            let to = to.or(match crease.kind {
                CreaseKind::Folded(Letter::Mountain) => Some(CollapseTo::Valley),
                CreaseKind::Folded(Letter::Valley) => Some(CollapseTo::Mountain),
                _ => None,
            })?;
            Some(CollapseCrease {
                a,
                b,
                to,
                angle: None,
            })
        };
        let hinges: Vec<CollapseCrease> = diff
            .added
            .iter()
            .filter_map(|id| change(id, Some(CollapseTo::Open)))
            .collect();
        let Some(on_hinge) = hinges.first().cloned() else {
            continue;
        };
        for at in meets.values().filter(|ids| ids.len() >= 3) {
            let k = at.len().min(6);
            for mask in 1..1usize << k {
                let flipped: Vec<EdgeId> = (0..k)
                    .filter(|b| mask & (1 << b) != 0)
                    .map(|b| at[b])
                    .collect();
                let turned: Vec<EdgeId> = diff
                    .reversed
                    .iter()
                    .copied()
                    .filter(|id| !flipped.contains(id))
                    .chain(
                        flipped
                            .iter()
                            .copied()
                            .filter(|id| !diff.reversed.contains(id)),
                    )
                    .collect();
                if turned.is_empty() {
                    continue;
                }
                let mut changes = hinges.clone();
                changes.extend(turned.iter().filter_map(|id| change(id, None)));
                let Ok(rewritten) = rewrite(child, &changes, CAP, &CompletionLimits::default())
                else {
                    refused += 1;
                    continue;
                };
                for parent in &rewritten.parents {
                    assert!(
                        same_form(parent, &step.parent, Mode::Search).is_err(),
                        "{}: {turned:?} gives the parent",
                        step.label
                    );
                    let (Some(a), Some(b)) = (
                        parent.resolve_point(on_hinge.a),
                        parent.resolve_point(on_hinge.b),
                    ) else {
                        continue;
                    };
                    let Some(line) = Line::from_points(a, b) else {
                        continue;
                    };
                    for kind in [ReverseKind::Inside, ReverseKind::Outside] {
                        for side in [Side::Positive, Side::Negative] {
                            let op = ReverseFold {
                                line,
                                side,
                                anchor: Seed::All,
                                kind,
                            };
                            assert!(
                                prove(
                                    parent,
                                    &Forward::Reverse(op, ReverseChoices::default()),
                                    child,
                                    CAP
                                )
                                .is_err(),
                                "{}: proven with {turned:?} turned",
                                step.label
                            );
                        }
                    }
                    parents += 1;
                }
            }
        }
    }
    eprintln!(
        "spine changed where three creases meet: {refused} rewrites refused, {parents} parents not proven"
    );
    assert!(refused + parents > 20);
}

/// A tip with a layer in its way (the engine's `reverse_tip_not_free`):
/// grown over that layer it lands, and the fold of the tip alone must not
/// prove that landing, however its flaps open.
#[test]
fn a_tip_held_by_another_layer_is_not_accepted() {
    let mut checked = 0;
    for seed in 0..200u64 {
        let mut rng = Rng::new(seed);
        let Ok(start) = random::folded(&mut rng) else {
            continue;
        };
        let Some(drawn) = random::reverse_fold(&start, &mut rng, 0.5) else {
            continue;
        };
        for kind in [ReverseKind::Inside, ReverseKind::Outside] {
            let op = ReverseFold {
                kind,
                ..drawn.clone()
            };
            let Ok(analysis) = start.analyse_reverse(&op) else {
                continue;
            };
            let mut ways = vec![ReverseChoices::default()];
            for flap in analysis.flaps.iter().filter(|f| f.openings.len() > 1) {
                ways = flap
                    .openings
                    .iter()
                    .map(|o| ReverseChoices {
                        openings: vec![o.stored.clone()],
                        order: None,
                    })
                    .collect();
            }
            for way in ways {
                let Err(CompoundRefused::Refused(refused)) = start.reverse_fold(&op, &way) else {
                    continue;
                };
                if refused.refusal.code() != "reverse_tip_not_free" {
                    continue;
                }
                let Some(Fix::IncludeFlaps { flaps }) = refused.fixes.first() else {
                    continue;
                };
                let Ok(section) = start.cross_section(&op.line, op.side) else {
                    continue;
                };
                let mut at: Vec<[f64; 2]> = analysis.flaps.iter().map(|f| f.flap.witness).collect();
                at.extend(flaps.iter().map(|&k| section.flaps[k].witness));
                let grown = ReverseFold {
                    anchor: Seed::Flaps { at },
                    ..op.clone()
                };
                let Ok(landed) =
                    Forward::Reverse(grown, ReverseChoices::default()).landings(&start, CAP)
                else {
                    continue;
                };
                for (_, child) in &landed {
                    let held = Forward::Reverse(op.clone(), way.clone());
                    assert!(
                        matches!(prove(&start, &held, child, CAP), Err(Unproven::Refused(_))),
                        "seed {seed}: a held tip proves a landing"
                    );
                    checked += 1;
                }
            }
        }
    }
    eprintln!("held tips: {checked} landings of the grown tip checked");
    assert!(checked > 0);
}

/// A plain fold's child is no reverse fold's: the family finds no reverse
/// fold from the plain fold's parent, and no reverse fold along its line
/// proves it.
#[test]
fn a_plain_fold_is_not_accepted_as_a_reverse_fold() {
    let mut checked = 0;
    for step in support::plain_steps(20) {
        assert!(
            !has_parent(&reverse_candidates(&step.child), &step.parent),
            "{}: a plain fold is explained as a reverse fold",
            step.label
        );
        for kind in [ReverseKind::Inside, ReverseKind::Outside] {
            let op = ReverseFold {
                line: step.fold.line,
                side: step.fold.side,
                anchor: step.fold.seed.clone(),
                kind,
            };
            assert!(
                prove(
                    &step.parent,
                    &Forward::Reverse(op, ReverseChoices::default()),
                    &step.child,
                    CAP
                )
                .is_err(),
                "{}: a reverse fold proves a plain fold's child",
                step.label
            );
        }
        checked += 1;
    }
    eprintln!("plain folds: {checked} not taken for reverse folds");
}

fn shifted(op: &ReverseFold, offset: f64) -> ReverseFold {
    ReverseFold {
        line: Line::new(op.line.n, op.line.d + offset).unwrap_or(op.line),
        ..op.clone()
    }
}

#[test]
fn a_near_miss_line_is_not_accepted() {
    for step in all_steps() {
        for offset in [5e-6, 5e-5] {
            let near = Forward::Reverse(shifted(&step.op, offset), step.choices.clone());
            assert!(
                prove(&step.parent, &near, &step.child, CAP).is_err(),
                "{}: a line {offset} off proves the child",
                step.label
            );
        }
    }
}

/// A line moved or turned is another fold.
#[test]
fn a_corrupted_forward_fold_fails_the_proof() {
    for step in all_steps() {
        let line = step.op.line;
        let (sin, cos) = 0.05f64.sin_cos();
        let n = [
            line.n[0] * cos - line.n[1] * sin,
            line.n[0] * sin + line.n[1] * cos,
        ];
        let foot = [line.n[0] * line.d, line.n[1] * line.d];
        let turned = ReverseFold {
            line: Line::new(n, n[0] * foot[0] + n[1] * foot[1]).unwrap_or(line),
            ..step.op.clone()
        };
        for corrupted in [shifted(&step.op, 0.03), turned] {
            assert!(
                prove(
                    &step.parent,
                    &Forward::Reverse(corrupted, ReverseChoices::default()),
                    &step.child,
                    CAP
                )
                .is_err(),
                "{}",
                step.label
            );
        }
        assert!(
            prove(&step.parent, &step.forward(), &step.child, CAP).is_ok(),
            "{}",
            step.label
        );
    }
}

#[test]
fn the_same_child_gives_the_same_candidates_in_the_same_order() {
    let steps = all_steps();
    for step in steps.iter().step_by(3) {
        let (first, second) = (
            reverse_candidates(&step.child),
            reverse_candidates(&step.child),
        );
        assert_eq!(first.len(), second.len(), "{}", step.label);
        for (a, b) in first.iter().zip(&second) {
            assert_eq!(a.family, b.family, "{}", step.label);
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
