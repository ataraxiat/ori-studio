//! Spec 6.4: the guided collapse, and spec 9's rule that a collapse never
//! counts as a named move.

use oristudio_fold::anchor::SheetSegment;
use oristudio_fold::{
    CompletionLimits, CreaseKind, Direction, Letter, PlainFold, Seed, Side, StartSide, State,
};
use oristudio_geometry::Line;
use oristudio_sequence::digest::StateRef;
use oristudio_sequence::equality::{Mode, runs, same_form};
use oristudio_sequence::fold_input::read_fold;
use oristudio_sequence::forms::FormSet;
use oristudio_sequence::guided::{GuidedCollapse, SUGGESTED_ORDER, collapse_on, guided_collapse};
use oristudio_sequence::plan::{
    FinalProof, MoveFamily, Plan, PlanStatus, Proof, Step, StepKind, StopReason, Summary,
};

mod support;

const CAP: usize = 16;

fn kabuto_forms() -> FormSet {
    let pattern = read_fold(&support::kabuto_fixture()).unwrap_or_else(|e| panic!("{e}"));
    FormSet::enumerate(&pattern, CAP, &CompletionLimits::default())
        .unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn the_kabuto_collapses_from_its_creased_sheet_to_each_of_its_orders() {
    let forms = kabuto_forms();
    assert_eq!(forms.len(), 9);
    for index in 0..forms.len() {
        let target = forms.form(index).unwrap_or_else(|e| panic!("{e}")).state;
        let step = guided_collapse(&target, CAP, &CompletionLimits::default())
            .unwrap_or_else(|e| panic!("order {index}: {e}"));
        same_form(&step.landed, &target, Mode::Search).unwrap_or_else(|d| panic!("{d}"));
        let replayed = step
            .op
            .apply(&step.creased)
            .unwrap_or_else(|e| panic!("{e}"));
        same_form(&replayed, &target, Mode::Search).unwrap_or_else(|d| panic!("{d}"));
        assert!(step.op.family().is_none(), "a collapse is no named move");

        let folded = runs(&target, CreaseKind::is_folded);
        let flat = runs(&step.creased, |k| matches!(k, CreaseKind::Flat(_)));
        assert!(
            runs(&step.creased, CreaseKind::is_folded).is_empty(),
            "the creased sheet is flat"
        );
        assert_eq!(flat.len(), folded.len(), "every needed crease and no other");
        for run in &folded {
            let CreaseKind::Folded(letter) = run.kind else {
                continue;
            };
            assert!(
                flat.iter().any(|f| f.kind == CreaseKind::Flat(letter)
                    && ((f.a == run.a && f.b == run.b) || (f.a == run.b && f.b == run.a))),
                "{run:?} is on the creased sheet with its letter"
            );
        }
        let count = |l: Letter| {
            folded
                .iter()
                .filter(|r| r.kind == CreaseKind::Folded(l))
                .count()
        };
        assert_eq!(step.sharpen.mountains.len(), count(Letter::Mountain));
        assert_eq!(step.sharpen.valleys.len(), count(Letter::Valley));
        assert_eq!(step.order.note, SUGGESTED_ORDER);
        let listed: usize = step.order.areas.iter().map(|a| a.creases.len()).sum();
        let edges = step
            .creased
            .creases()
            .iter()
            .filter(|c| matches!(c.kind, CreaseKind::Flat(_)))
            .count();
        assert_eq!(listed, edges, "the areas list every crease once");
    }
}

#[test]
fn the_kabuto_guided_collapse_step() {
    let target = kabuto_forms()
        .form(0)
        .unwrap_or_else(|e| panic!("{e}"))
        .state;
    let step = guided_collapse(&target, CAP, &CompletionLimits::default())
        .unwrap_or_else(|e| panic!("{e}"));
    let content = serde_json::json!({
        "sharpen": step.sharpen,
        "order": step.order,
        "op": step.op,
    });
    eprintln!(
        "{}",
        serde_json::to_string_pretty(&content).unwrap_or_else(|e| panic!("{e}"))
    );
    let [front, back] = step.pictures();
    assert!(front.starts_with("<svg") && back.starts_with("<svg"));
    if let Some(dir) = std::env::var_os("GUIDED_PICTURES") {
        let dir = std::path::PathBuf::from(dir);
        for (name, svg) in [
            ("kabuto-collapsed-front.svg", front),
            ("kabuto-collapsed-back.svg", back),
            (
                "kabuto-creased-sheet.svg",
                oristudio_sequence::paint::front_svg(&step.creased),
            ),
        ] {
            std::fs::write(dir.join(name), svg).unwrap_or_else(|e| panic!("{e}"));
        }
    }
}

#[test]
fn a_collapse_never_counts_as_a_named_move() {
    assert_eq!(
        StepKind::GuidedCollapse { order: None }.proof(),
        Proof::Guidance
    );
    let target = kabuto_forms()
        .form(0)
        .unwrap_or_else(|e| panic!("{e}"))
        .state;
    let step = guided_collapse(&target, CAP, &CompletionLimits::default())
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(step.op.family(), None);
    let collapse = Step::new(
        StepKind::GuidedCollapse { order: None },
        step.op.clone(),
        StateRef::of(&step.creased),
        StateRef::of(&step.landed),
        Vec::new(),
        Vec::new(),
        None,
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let plan = Plan {
        version: oristudio_sequence::plan::PLAN_VERSION,
        tool_version: oristudio_sequence::plan::TOOL_VERSION.to_string(),
        engine_version: oristudio_fold::FOLD_ENGINE_VERSION,
        input_hash: String::new(),
        order: Vec::new(),
        status: PlanStatus::CollapseOnly,
        start: oristudio_fold::StartSide::Front,
        steps: vec![collapse.clone()],
        creasing: None,
        flat_lines: Vec::new(),
        summary: Summary {
            folded_creases: 20,
            by_moves: 0,
            by_bases: 0,
            by_collapse: 20,
            final_proof: FinalProof::Passed,
            unresolved_creases: 0,
            time_ms: 0,
            states_searched: 0,
            stop_reason: StopReason::Complete,
        },
        stop: None,
        refusal: None,
        judgement_folds: Vec::new(),
        failure: None,
    };
    assert_eq!(plan.moves().count(), 0);
    let mut wire = serde_json::to_value(&collapse).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(wire["proof"], "guidance");
    wire["proof"] = "replayed".into();
    assert!(
        serde_json::from_value::<Step>(wire.clone()).is_err(),
        "a collapse stored as replayed does not read"
    );
    wire["kind"] = "move".into();
    wire["family"] = "valley".into();
    assert!(
        serde_json::from_value::<Step>(wire).is_err(),
        "a collapse stored as a named move does not read"
    );
    assert!(
        Step::new(
            StepKind::Move {
                family: MoveFamily::Valley
            },
            step.op.clone(),
            StateRef::of(&step.creased),
            StateRef::of(&step.landed),
            Vec::new(),
            Vec::new(),
            None,
        )
        .is_err(),
        "a collapse cannot be built as a named move"
    );
    let _: Option<MoveFamily> = step.op.family();
}

/// A target with flat creases of its own: its order's witnesses share faces
/// on the creased sheet, which has none, so the order is found among the
/// collapse's completions instead.
#[test]
fn each_known_base_collapses_from_its_creased_sheet() {
    for base in oristudio_sequence::bases::ALL {
        let target = oristudio_sequence::bases::sequence(base)
            .unwrap_or_else(|e| panic!("{e}"))
            .replay(oristudio_fold::Sheet::square())
            .unwrap_or_else(|e| panic!("{e}"))
            .pop()
            .unwrap_or_else(|| panic!("no state"));
        let step = guided_collapse(&target, 64, &CompletionLimits::default())
            .unwrap_or_else(|e| panic!("{base:?}: {e}"));
        same_form(&step.landed, &target, Mode::Search).unwrap_or_else(|d| panic!("{base:?}: {d}"));
        let own = oristudio_fold::WitnessOrder::of_state(&target);
        let oristudio_sequence::plan_op::PlanOp::Collapse { order, .. } = &step.op else {
            panic!("{base:?}: not a collapse");
        };
        eprintln!(
            "{base:?}: collapses, order {}",
            if own.as_ref() == Some(order) {
                "the target's own"
            } else {
                "found among the completions"
            }
        );
    }
}

type Point = [f64; 2];

fn near(p: Point, q: Point) -> bool {
    (p[0] - q[0]).hypot(p[1] - q[1]) < 1e-9
}

fn same_segment(a: &SheetSegment, b: &SheetSegment) -> bool {
    (near(a.a, b.a) && near(a.b, b.b)) || (near(a.a, b.b) && near(a.b, b.a))
}

fn on_border(p: Point) -> bool {
    p.iter().any(|c| c.abs() < 1e-9 || (c - 1.0).abs() < 1e-9)
}

/// Every mountain and valley the collapse folds, with its letter.
fn collapse_creases(step: &GuidedCollapse) -> Vec<(SheetSegment, Letter)> {
    let mountains = step
        .sharpen
        .mountains
        .iter()
        .map(|s| (*s, Letter::Mountain));
    let valleys = step.sharpen.valleys.iter().map(|s| (*s, Letter::Valley));
    mountains.chain(valleys).collect()
}

/// The four reflections of the unit square.
fn reflections() -> [fn(Point) -> Point; 4] {
    [
        |[x, y]| [1.0 - x, y],
        |[x, y]| [x, 1.0 - y],
        |[x, y]| [y, x],
        |[x, y]| [1.0 - y, 1.0 - x],
    ]
}

fn keeps_the_pattern(creases: &[(SheetSegment, Letter)], map: fn(Point) -> Point) -> bool {
    creases.iter().all(|(s, letter)| {
        let image = SheetSegment::new(map(s.a), map(s.b));
        creases
            .iter()
            .any(|(t, l)| l == letter && same_segment(t, &image))
    })
}

/// Each pattern the working order is checked on: a collapse of the first
/// finished form of the kabuto and of r069-s07.
fn collapses() -> Vec<(&'static str, GuidedCollapse)> {
    ["kabuto", "r069-s07"]
        .into_iter()
        .map(|name| {
            let path = support::repo_root().join(format!("tests/fixtures/flat-folder/{name}.fold"));
            let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
            let pattern = read_fold(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
            let target = FormSet::enumerate(&pattern, CAP, &CompletionLimits::default())
                .unwrap_or_else(|e| panic!("{name}: {e}"))
                .form(0)
                .unwrap_or_else(|e| panic!("{name}: {e}"))
                .state;
            let step = guided_collapse(&target, CAP, &CompletionLimits::default())
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            (name, step)
        })
        .collect()
}

/// Spec 6.4: the working order starts at the interior vertex nearest the
/// centre with the most folded creases.
#[test]
fn the_working_order_starts_at_the_busiest_interior_vertex_nearest_the_centre() {
    for (name, step) in collapses() {
        let creases = collapse_creases(&step);
        let mut vertices: Vec<Point> = Vec::new();
        for (s, _) in &creases {
            for p in [s.a, s.b] {
                if !vertices.iter().any(|&q| near(p, q)) {
                    vertices.push(p);
                }
            }
        }
        let degree = |v: Point| {
            creases
                .iter()
                .filter(|(s, _)| near(s.a, v) || near(s.b, v))
                .count()
        };
        let from_centre = |v: Point| (v[0] - 0.5).hypot(v[1] - 0.5);
        let expected = vertices
            .iter()
            .copied()
            .filter(|&v| !on_border(v))
            .min_by(|&a, &b| {
                degree(b)
                    .cmp(&degree(a))
                    .then(from_centre(a).total_cmp(&from_centre(b)))
            })
            .unwrap_or_else(|| panic!("{name}: no interior vertex"));
        let first = step
            .order
            .areas
            .first()
            .unwrap_or_else(|| panic!("{name}: no area"));
        assert!(
            near(first.vertex, expected),
            "{name}: starts at {:?}, not {expected:?}",
            first.vertex
        );
        assert_eq!(first.reach, Some(0), "{name}");
    }
}

/// Spec 6.4: from there outwards along connected creases, so no area is
/// reached by fewer creases than the one before it, and an area no path of
/// creases joins to the start comes last.
#[test]
fn the_working_order_goes_outwards_along_creases() {
    for (name, step) in collapses() {
        let rank = |r: Option<usize>| r.unwrap_or(usize::MAX);
        let reaches: Vec<usize> = step.order.areas.iter().map(|a| rank(a.reach)).collect();
        assert!(
            reaches.windows(2).all(|w| w[0] <= w[1]),
            "{name}: {reaches:?}"
        );
    }
}

/// Spec 6.4: mirror-image areas are paired. A pair sits side by side in the
/// order, and the second is the first's image in a reflection of the sheet
/// that keeps every crease and its letter. An area left unpaired has no
/// such partner left.
#[test]
fn mirror_areas_are_paired() {
    let mut pairs = 0;
    for (name, step) in collapses() {
        let creases = collapse_creases(&step);
        let areas = &step.order.areas;
        let mirrors: Vec<_> = reflections()
            .into_iter()
            .filter(|&map| keeps_the_pattern(&creases, map))
            .collect();
        if name == "kabuto" {
            assert_eq!(areas[1].mirror, Some(2));
            assert!(near(areas[1].vertex, [0.25, 0.25]) && near(areas[2].vertex, [0.75, 0.75]));
        }
        for (i, area) in areas.iter().enumerate() {
            match area.mirror {
                Some(j) => {
                    pairs += 1;
                    assert_ne!(i, j, "{name}: area {i} is its own mirror");
                    assert_eq!(areas[j].mirror, Some(i), "{name}: {i} and {j} not mutual");
                    assert_eq!(i.abs_diff(j), 1, "{name}: {i} and {j} are not side by side");
                    assert!(
                        mirrors
                            .iter()
                            .any(|map| near(map(area.vertex), areas[j].vertex)),
                        "{name}: {i} and {j} are no mirror images"
                    );
                }
                None => {
                    for map in &mirrors {
                        let image = map(area.vertex);
                        let taken = areas
                            .iter()
                            .any(|a| near(a.vertex, image) && (a.mirror.is_some()));
                        let itself = near(image, area.vertex);
                        let absent = !areas.iter().any(|a| near(a.vertex, image));
                        assert!(
                            itself || taken || absent,
                            "{name}: area {i} has an unpaired mirror image at {image:?}"
                        );
                    }
                }
            }
        }
    }
    assert_eq!(
        pairs, 2,
        "the kabuto's two diagonal vertices pair, r069-s07 has no mirror"
    );
}

fn on_segment(p: Point, s: &SheetSegment) -> bool {
    let (d, e) = (
        [s.b[0] - s.a[0], s.b[1] - s.a[1]],
        [p[0] - s.a[0], p[1] - s.a[1]],
    );
    let length = d[0].hypot(d[1]);
    let along = (d[0] * e[0] + d[1] * e[1]) / length;
    ((d[0] * e[1] - d[1] * e[0]) / length).abs() < 1e-9 && along > -1e-9 && along < length + 1e-9
}

/// Every crease of the creased sheet, split where creases meet, belongs to
/// exactly one area, and lies along one of the runs the step sharpens.
#[test]
fn every_collapse_crease_belongs_to_exactly_one_area() {
    for (name, step) in collapses() {
        let vertices = step.creased.vertices();
        let edges: Vec<SheetSegment> = step
            .creased
            .creases()
            .iter()
            .filter(|c| matches!(c.kind, CreaseKind::Flat(_)))
            .map(|c| {
                let [a, b] = c.vertices.map(|v| vertices[v.0 as usize]);
                SheetSegment::new(a, b)
            })
            .collect();
        let listed: Vec<&SheetSegment> = step
            .order
            .areas
            .iter()
            .flat_map(|a| a.creases.iter())
            .collect();
        assert_eq!(listed.len(), edges.len(), "{name}");
        for e in &edges {
            let owners = listed.iter().filter(|t| same_segment(e, t)).count();
            assert_eq!(owners, 1, "{name}: {e:?} is in {owners} areas");
        }
        let runs: Vec<SheetSegment> = collapse_creases(&step)
            .into_iter()
            .map(|(s, _)| s)
            .collect();
        for e in &edges {
            assert!(
                runs.iter()
                    .any(|r| on_segment(e.a, r) && on_segment(e.b, r)),
                "{name}: {e:?} is on no sharpened crease"
            );
        }
        for area in &step.order.areas {
            assert!(
                area.creases
                    .iter()
                    .all(|c| near(c.a, area.vertex) || near(c.b, area.vertex)),
                "{name}: an area lists a crease that does not meet its vertex"
            );
        }
    }
}

/// The flat sheet creased edge to edge along every line the collapse folds,
/// as a plan's precreases leave it.
fn creased_along_whole_lines(name: &str, target: &State, step: &GuidedCollapse) -> State {
    let mut sheet =
        State::flat(target.sheet().clone(), StartSide::Front).unwrap_or_else(|e| panic!("{e}"));
    let mut lines: Vec<(Line, Direction)> = Vec::new();
    for (segments, direction) in [
        (&step.sharpen.mountains, Direction::Mountain),
        (&step.sharpen.valleys, Direction::Valley),
    ] {
        for segment in segments {
            let line = Line::from_points(segment.a, segment.b).unwrap_or_else(|| panic!("no line"));
            if !lines.iter().any(|(l, _)| l.approx_eq(&line)) {
                lines.push((line, direction));
            }
        }
    }
    for (line, direction) in lines {
        sheet = [Side::Positive, Side::Negative]
            .into_iter()
            .find_map(|side| {
                sheet
                    .precrease(&PlainFold::new(line, side, direction).with_seed(Seed::All))
                    .ok()
            })
            .unwrap_or_else(|| panic!("{name}: {line:?} does not precrease"))
            .state;
    }
    sheet
}

/// A plan's precreases can leave the sheet with more flat creases than the
/// collapse folds: every line it folds creased edge to edge. The collapse
/// still lands the target, read from the target, however few orders of the
/// split sheet it may try.
#[test]
fn a_collapse_lands_from_a_sheet_creased_along_whole_lines() {
    let path = support::repo_root().join("tests/fixtures/cp-instructions/frog-lily.fold");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
    let pattern = read_fold(&text).unwrap_or_else(|e| panic!("{e}"));
    let frog_lily = FormSet::enumerate(&pattern, 1, &CompletionLimits::default())
        .unwrap_or_else(|e| panic!("{e}"));
    for (name, forms) in [("kabuto", kabuto_forms()), ("frog-lily", frog_lily)] {
        let index = 0;
        let target = forms.form(index).unwrap_or_else(|e| panic!("{e}")).state;
        let step = guided_collapse(&target, CAP, &CompletionLimits::default())
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let sheet = creased_along_whole_lines(name, &target, &step);
        let op = collapse_on(&sheet, &step.op, &target, 1, &CompletionLimits::default())
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let landed = op.apply(&sheet).unwrap_or_else(|e| panic!("{e}"));
        same_form(&landed, &target, Mode::Search).unwrap_or_else(|d| panic!("{name}: {d}"));
    }
}

/// A state the search reached by undoing moves keeps those moves' creases
/// flat, and a plan's precreases do not make them, so one can run through
/// the centre of a face of the creased sheet. The collapse still lands that
/// state when it must read the order again: here its stored order is another
/// order's.
#[test]
fn a_collapse_lands_on_a_target_with_flat_creases_the_sheet_lacks() {
    let forms = kabuto_forms();
    for index in 0..forms.len() {
        let finished = forms.form(index).unwrap_or_else(|e| panic!("{e}")).state;
        let sharpened = guided_collapse(&finished, CAP, &CompletionLimits::default())
            .unwrap_or_else(|e| panic!("order {index}: {e}"));
        let sheet = creased_along_whole_lines("kabuto", &finished, &sharpened);
        let centre = sheet
            .face_witness(sheet.faces()[0].id)
            .unwrap_or_else(|| panic!("no centre"));
        let at = finished
            .image_of(centre)
            .unwrap_or_else(|| panic!("order {index}: {centre:?} is on no face"));
        let line = Line::from_points(at, [at[0] + 1.0, at[1]]).unwrap_or_else(|| panic!("no line"));
        let target = finished
            .precrease(
                &PlainFold::new(line, Side::Positive, Direction::Valley).with_seed(Seed::All),
            )
            .unwrap_or_else(|e| panic!("order {index}: {e}"))
            .state;
        assert!(
            target.face_at(centre).is_none(),
            "order {index}: the target has a flat crease through {centre:?}"
        );
        let other = (index + 1) % forms.len();
        let elsewhere = forms.form(other).unwrap_or_else(|e| panic!("{e}")).state;
        let step = guided_collapse(&elsewhere, CAP, &CompletionLimits::default())
            .unwrap_or_else(|e| panic!("order {other}: {e}"));
        let op = collapse_on(&sheet, &step.op, &target, 1, &CompletionLimits::default())
            .unwrap_or_else(|e| panic!("order {index}: {e}"));
        let landed = op.apply(&sheet).unwrap_or_else(|e| panic!("{e}"));
        same_form(&landed, &target, Mode::Search).unwrap_or_else(|d| panic!("order {index}: {d}"));
    }
}
