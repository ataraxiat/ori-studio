//! Locating creases (spec 6.5, 9 "Creasing"): the thirds reference test,
//! Kabuto's precreases, a move's reference on a folded model, the labels, and
//! the wording rules.

use oristudio_fold::ImportKind;
use oristudio_fold::anchor::SheetSegment;
use oristudio_fold::{Axiom, Direction, PlainFold, Side, State};
use oristudio_geometry::{CornerName, EdgeSide, Line, LineIndex, Sheet, TOL};
use oristudio_sequence::creasing::{
    Accuracy, Construction, CreasingPlan, FoldTarget, How, Lettering, Made, PaperSide, PlanBuilder,
    PrecreaseOptions, Requested, Role, StepId, StepSpec, Taint, check_description,
    check_instruction, check_label, find_reference, judge_on_folded, locate, plan_precreases,
};
use oristudio_sequence::equality::{Mode, same_form};

mod support;

fn unit() -> Sheet {
    Sheet::unit_square()
}

fn line(a: [f64; 2], b: [f64; 2]) -> Line {
    Line::from_points(a, b).unwrap_or_else(|| panic!("no line"))
}

fn plan_of(lines: &[Line]) -> CreasingPlan {
    let requested: Vec<Requested> = lines
        .iter()
        .enumerate()
        .map(|(i, l)| Requested {
            line: *l,
            tag: i as u32 + 1,
        })
        .collect();
    plan_precreases(unit(), &requested, &PrecreaseOptions::default())
        .unwrap_or_else(|e| panic!("{e}"))
}

fn describe(plan: &CreasingPlan) -> String {
    plan.steps()
        .iter()
        .map(|s| {
            format!(
                "{:>2} {:?} {:?}: {}",
                s.id.0,
                s.role,
                s.accuracy(),
                plan.instruction(s.id)
                    .unwrap_or_else(|| "(by eye)".to_string())
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The whole plan's claims, checked again from its JSON.
fn round_trips(plan: &CreasingPlan) {
    let json = serde_json::to_value(plan).unwrap_or_else(|e| panic!("{e}"));
    let back: CreasingPlan = serde_json::from_value(json).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(&back, plan);
}

#[test]
fn a_third_is_located_by_folding() {
    let diagonal = line([0.0, 0.0], [1.0, 1.0]);
    let slant = line([0.0, 1.0], [0.5, 0.0]);
    let third = line([1.0 / 3.0, 0.0], [1.0 / 3.0, 1.0]);
    let two_thirds = line([2.0 / 3.0, 0.0], [2.0 / 3.0, 1.0]);
    let across_third = line([0.0, 1.0 / 3.0], [1.0, 1.0 / 3.0]);
    let across_two_thirds = line([0.0, 2.0 / 3.0], [1.0, 2.0 / 3.0]);
    let plan = plan_of(&[
        diagonal,
        slant,
        third,
        two_thirds,
        across_third,
        across_two_thirds,
    ]);
    eprintln!("{}", describe(&plan));

    assert_eq!(plan.counts().approximate + plan.counts().by_eye, 0);
    for tag in 1..=6 {
        let step = plan
            .step_for(tag)
            .unwrap_or_else(|| panic!("line {tag} has no step"));
        assert_eq!(step.accuracy(), Accuracy::Exact, "line {tag}");
        assert!(step.unfindable_marks.is_empty(), "line {tag}");
        step.check_wording()
            .unwrap_or_else(|e| panic!("line {tag}: {e}"));
    }

    let step = plan.step_for(3).unwrap_or_else(|| panic!("no third"));
    let How::Exact { construction } = &step.how else {
        panic!("the third is not exact: {:?}", step.how);
    };
    let found = construction
        .geometry()
        .and_then(|g| g.certify(plan.sheet(), &step.line));
    assert!(
        found.is_some_and(|c| c.err <= TOL),
        "the construction does not land on the third"
    );
    let sentence = construction.sentence();
    assert!(check_instruction(&sentence).is_ok(), "{sentence}");
    let description = step
        .description
        .as_ref()
        .unwrap_or_else(|| panic!("the third has no description"))
        .sentence();
    assert!(
        description.contains("third"),
        "after the construction, the description names the fraction: {description}"
    );
    assert!(
        check_instruction(&description).is_err() && check_description(&description).is_ok(),
        "a fraction is a description, never an instruction: {description}"
    );
    for mark in plan.marks() {
        eprintln!(
            "point {} at {:?}, on {} lines, pinched by {:?}",
            mark.letter.name(),
            mark.at,
            mark.through.len(),
            mark.pinched_by
        );
    }
    plan.validate().unwrap_or_else(|e| panic!("{e}"));
    round_trips(&plan);
}

#[test]
fn the_reference_construction_is_found_when_only_its_lines_are_asked() {
    let diagonal = line([0.0, 0.0], [1.0, 1.0]);
    let slant = line([0.0, 1.0], [0.5, 0.0]);
    let third = line([1.0 / 3.0, 0.0], [1.0 / 3.0, 1.0]);
    let plan = plan_of(&[diagonal, slant, third]);
    eprintln!("{}", describe(&plan));
    let third_step = plan.step_for(3).unwrap_or_else(|| panic!("no third"));
    assert!(third_step.how.is_exact());
    let mark = plan
        .marks()
        .iter()
        .find(|m| (m.at[0] - 1.0 / 3.0).abs() < 1e-9 && (m.at[1] - 1.0 / 3.0).abs() < 1e-9)
        .unwrap_or_else(|| panic!("the crossing at one third is not a lettered point"));
    assert!(mark.through.len() >= 2);
    plan.validate().unwrap_or_else(|e| panic!("{e}"));
}

fn kabuto_lines() -> Vec<Requested> {
    let pattern = oristudio_sequence::fold_input::read_fold(&support::kabuto_fixture())
        .unwrap_or_else(|e| panic!("{e}"));
    let mut index = LineIndex::new(TOL);
    let mut requested = Vec::new();
    for segment in &pattern.input.segments {
        if segment.kind == ImportKind::Border {
            continue;
        }
        let Some(line) = Line::from_points(segment.from, segment.to) else {
            continue;
        };
        let (id, new) = index.insert(line);
        if new {
            requested.push(Requested {
                line,
                tag: id as u32 + 1,
            });
        }
    }
    requested
}

#[test]
fn kabuto_has_an_exact_plan_or_an_honest_label_for_every_line() {
    let requested = kabuto_lines();
    let plan = plan_precreases(unit(), &requested, &PrecreaseOptions::default())
        .unwrap_or_else(|e| panic!("{e}"));
    let counts = plan.counts();
    eprintln!(
        "kabuto: {} lines, {} steps, exact {}, approximate {}, by eye {}\n{}",
        requested.len(),
        plan.steps().len(),
        counts.exact,
        counts.approximate,
        counts.by_eye,
        describe(&plan)
    );
    assert_eq!(requested.len(), 13);
    for request in &requested {
        let step = plan
            .step_for(request.tag)
            .unwrap_or_else(|| panic!("line {} has no step", request.tag));
        match step.accuracy() {
            Accuracy::Exact => assert!(step.how.sentence().is_some()),
            Accuracy::Approximate { error_percent } => {
                assert!(error_percent > 0.0 && step.accuracy().label().is_some());
            }
            Accuracy::ByEye => assert_eq!(step.accuracy().label().as_deref(), Some("By eye")),
        }
    }
    assert_eq!(
        counts.exact + counts.approximate + counts.by_eye,
        requested.len()
    );
    assert!(plan.is_followable());
    plan.validate().unwrap_or_else(|e| panic!("{e}"));
    round_trips(&plan);
    let again = plan_precreases(unit(), &requested, &PrecreaseOptions::default())
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(again, plan, "the plan is the same every run");
}

#[test]
fn a_helper_crease_stays_in_the_plan() {
    let diagonal = line([0.0, 0.0], [1.0, 1.0]);
    let slant = line([0.0, 1.0], [0.5, 0.0]);
    let third = line([1.0 / 3.0, 0.0], [1.0 / 3.0, 1.0]);
    let plan = plan_of(&[diagonal, slant, third]);
    let helpers: Vec<_> = plan
        .steps()
        .iter()
        .filter(|s| s.role == Role::Helper)
        .collect();
    assert!(!helpers.is_empty(), "{}", describe(&plan));
    assert!(helpers.iter().all(|s| s.how.is_exact()));
    assert!(
        helpers
            .iter()
            .any(|s| matches!(s.made, Made::Pinches { .. })),
        "the midline is a pinch, not a whole crease"
    );
}

#[test]
fn lines_that_are_edges_or_off_the_paper_are_set_aside() {
    let edge = line([0.0, 0.0], [1.0, 0.0]);
    let off = line([2.0, 0.0], [2.0, 1.0]);
    let diagonal = line([0.0, 0.0], [1.0, 1.0]);
    let again = line([0.5, 0.5], [2.0, 2.0]);
    let plan = plan_of(&[edge, off, diagonal, again]);
    assert_eq!(plan.free(), &[1]);
    assert_eq!(plan.off_sheet(), &[2]);
    let step = plan
        .step_for(3)
        .unwrap_or_else(|| panic!("the diagonal has no step"));
    assert_eq!(step.for_lines, vec![3, 4], "one fold makes both requests");
}

fn at_angle(through: [f64; 2], degrees: f64) -> Line {
    let (s, c) = degrees.to_radians().sin_cos();
    Line::from_point_direction(through, [c, s]).unwrap_or_else(|| panic!("no line"))
}

#[test]
fn a_line_with_no_exact_construction_is_labelled_never_exact() {
    let near = line([0.0, 0.0], [1.0, 0.99]);
    let awkward = at_angle([0.5, 0.5], 17.0);
    let plan = plan_of(&[near, awkward]);
    eprintln!("{}", describe(&plan));

    let close = plan.step_for(1).unwrap_or_else(|| panic!("no step"));
    let Accuracy::Approximate { error_percent } = close.accuracy() else {
        panic!(
            "a line a hair off the diagonal is approximate: {:?}",
            close.how
        );
    };
    assert!(
        error_percent > 0.0 && error_percent <= 3.0,
        "{error_percent}"
    );
    let label = close
        .accuracy()
        .label()
        .unwrap_or_else(|| panic!("no label"));
    assert!(
        label.starts_with("Approximate") && label.contains('%'),
        "{label}"
    );
    assert!(check_label(&label).is_ok());
    assert!(
        check_instruction(&label).is_err(),
        "a percentage is for labels only"
    );

    let far = plan.step_for(2).unwrap_or_else(|| panic!("no step"));
    assert_eq!(far.how, How::ByEye);
    assert_eq!(far.accuracy().label().as_deref(), Some("By eye"));
    assert!(far.how.sentence().is_none(), "the step shows the target");

    for step in plan.steps() {
        assert!(!step.how.is_exact(), "step {}", step.id.0);
    }
    plan.validate().unwrap_or_else(|e| panic!("{e}"));
    round_trips(&plan);
}

#[test]
fn the_label_survives_into_the_step_data() {
    let plan = plan_of(&[line([0.0, 0.0], [1.0, 0.99]), at_angle([0.5, 0.5], 17.0)]);
    let json = serde_json::to_value(&plan).unwrap_or_else(|e| panic!("{e}"));
    let steps = json["steps"]
        .as_array()
        .unwrap_or_else(|| panic!("no steps"));
    assert_eq!(steps[0]["how"]["kind"], "approximate");
    assert!(steps[0]["how"]["error_percent"].as_f64().is_some());
    assert_eq!(steps[1]["how"]["kind"], "by_eye");
}

#[test]
fn an_exact_step_cannot_cite_an_approximate_one() {
    let sheet = unit();
    let mut builder = PlanBuilder::new(sheet);
    let spec = |line: Line, segment: [[f64; 2]; 2]| StepSpec {
        role: Role::Target,
        line,
        segment,
        made: Made::Whole,
        side: PaperSide::Front,
        for_lines: Vec::new(),
        unfindable_marks: Vec::new(),
    };
    let near = line([0.0, 0.0], [1.0, 0.99]);
    builder
        .push_approximate(
            spec(near, [[0.0, 0.0], [1.0, 0.99]]),
            2,
            0,
            vec![
                builder.corner(CornerName::Se),
                builder.corner(CornerName::Nw),
            ],
        )
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        builder.exact_ref(StepId(1)),
        None,
        "an approximate step hands out no reference"
    );
    let plan = builder.finish().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(plan.counts().approximate, 1);

    // A step that would build on the approximate crease, written by hand: the
    // same bisector, once citing the approximate step and once citing an
    // exact one. Only the citation differs.
    let bottom = line([0.0, 0.0], [1.0, 0.0]);
    let bisector = |other: &Line| {
        oristudio_geometry::Construction::O3 {
            m1: bottom,
            m2: *other,
        }
        .lines(&sheet)
        .first()
        .map(|r| r.line)
        .unwrap_or_else(|| panic!("no bisector"))
    };
    let forged = |cites: Line, made_by: u32, segment: [[f64; 2]; 2], plan: &CreasingPlan| {
        let mut json = serde_json::to_value(plan).unwrap_or_else(|e| panic!("{e}"));
        let made = bisector(&cites);
        let (a, b) = sheet.clip(&made).unwrap_or_else(|| panic!("off the sheet"));
        let step = serde_json::json!({
            "id": 2, "role": "target", "line": made, "segment": [a, b],
            "made": {"kind": "whole"}, "how": {
                "kind": "exact",
                "construction": {
                    "axiom": 3,
                    "inputs": [
                        {"kind": "edge", "side": "bottom", "segment": [[0.0, 0.0], [1.0, 0.0]]},
                        {"kind": "crease", "made_by": made_by, "segment": segment}
                    ],
                    "root": 0
                }
            },
            "side": "front", "for_lines": []
        });
        if let Some(steps) = json["steps"].as_array_mut() {
            steps.push(step);
        }
        serde_json::from_value::<CreasingPlan>(json)
    };
    let refused = forged(near, 1, [[0.0, 0.0], [1.0, 0.99]], &plan)
        .err()
        .unwrap_or_else(|| panic!("an exact step citing an approximate one was accepted"));
    assert!(
        refused.to_string().contains("not exact"),
        "refused for the wrong reason: {refused}"
    );

    let exact_one = plan_of(&[line([0.0, 0.0], [1.0, 1.0])]);
    let diagonal = line([0.0, 0.0], [1.0, 1.0]);
    forged(diagonal, 1, [[0.0, 0.0], [1.0, 1.0]], &exact_one)
        .unwrap_or_else(|e| panic!("the control, citing an exact step, was refused: {e}"));
}

#[test]
fn a_construction_that_does_not_land_is_refused_as_exact() {
    let plan = plan_of(&[line([0.0, 0.0], [1.0, 1.0])]);
    let mut json = serde_json::to_value(&plan).unwrap_or_else(|e| panic!("{e}"));
    let moved = line([0.0, 0.0], [1.0, 0.98]);
    json["steps"][0]["line"] = serde_json::to_value(moved).unwrap_or_else(|e| panic!("{e}"));
    let refused = serde_json::from_value::<CreasingPlan>(json)
        .err()
        .unwrap_or_else(|| panic!("a corrupted exact step was accepted"));
    assert!(refused.to_string().contains("labelled exact"), "{refused}");
}

#[test]
fn an_exact_claim_needs_two_exact_lines_at_every_mark() {
    let mut builder = PlanBuilder::new(unit());
    let bottom = builder.edge(EdgeSide::Bottom);
    let left = builder.edge(EdgeSide::Left);
    assert!(builder.mark([0.0, 0.0], &[bottom.clone(), left]).is_ok());
    assert!(
        builder.mark([0.3, 0.0], &[bottom]).is_err(),
        "one line does not find a point"
    );
}

#[test]
fn the_wording_check_rejects_measurements_and_coordinates() {
    for bad in [
        "Fold the edge 3 cm in.",
        "Fold the edge 3cm in.",
        "Crease 5 mm from the edge.",
        "Fold at 45 degrees.",
        "Fold at 45°.",
        "Fold through (0.5, 0.25).",
        "Fold through [1, 2].",
        "Fold along x = 0.5.",
        "Fold to 0.3333 of the side.",
        "Use a ruler.",
        "Measure along the edge.",
        "Fold one inch in.",
        "Fold through 0.5, 0.25.",
    ] {
        assert!(check_instruction(bad).is_err(), "accepted: {bad}");
        assert!(check_description(bad).is_err(), "accepted: {bad}");
        assert!(check_label(bad).is_err(), "accepted: {bad}");
    }
    for bad in [
        "Fold it in half.",
        "Fold to one third of the way.",
        "Fold to 1/3 of the edge.",
        "Fold about 2% in.",
    ] {
        assert!(check_instruction(bad).is_err(), "accepted: {bad}");
    }
}

#[test]
fn the_wording_check_accepts_the_allowed_forms() {
    for good in [
        "Fold the bottom edge onto the crease from step 2.",
        "Fold point A onto point B.",
        "Crease through the top-left corner and point C.",
        "Fold the bottom-right corner onto the top-left corner.",
        "Fold the edge onto the crease, moving the visible flap.",
        "Press the crease from step 3 a little further, where the next fold meets it.",
    ] {
        assert!(check_instruction(good).is_ok(), "{good}");
    }
    assert!(
        check_description(
            "It meets the bottom edge, one third of the way along it from the bottom-left corner."
        )
        .is_ok()
    );
    assert!(check_description("It meets the left edge at 1/3.").is_ok());
    assert!(check_label("Approximate: about 0.7% of the paper's side off").is_ok());
    assert!(check_label("By eye").is_ok());
}

#[test]
fn every_sentence_a_plan_renders_passes_the_check() {
    let mut lines: Vec<Line> = kabuto_lines().into_iter().map(|r| r.line).collect();
    lines.push(line([0.0, 0.0], [1.0, 0.99]));
    lines.push(at_angle([0.5, 0.5], 17.0));
    lines.push(line([1.0 / 3.0, 0.0], [1.0 / 3.0, 1.0]));
    let plan = plan_of(&lines);
    for step in plan.steps() {
        step.check_wording()
            .unwrap_or_else(|e| panic!("step {}: {e}", step.id.0));
        if let Some(sentence) = step.how.sentence() {
            assert!(!sentence.contains('%'), "{sentence}");
        }
    }
}

fn kite() -> support::Classic {
    support::classics()
        .into_iter()
        .find(|c| c.name == "kite-base")
        .unwrap_or_else(|| panic!("no kite-base"))
}

#[test]
fn fold_the_edge_to_the_centre_line_is_found_on_the_kite_fold() {
    let kite = kite();
    let mut lettering = Lettering::new();
    let mut found = 0;
    for (i, op) in kite.ops.iter().enumerate() {
        let support::ClassicOp::Fold { fold } = op else {
            continue;
        };
        let state = &kite.path[i];
        let target = FoldTarget::Model(fold.line);
        let Some(located) = find_reference(state, &target, &Taint::default(), &mut lettering)
        else {
            eprintln!("kite step {i}: no clean reference");
            continue;
        };
        let How::Exact { construction } = &located.how else {
            panic!("a found reference is exact: {:?}", located.how);
        };
        eprintln!(
            "kite step {i}: O{} {} (flaps {})",
            construction.axiom(),
            construction.sentence(),
            located.flaps.len()
        );
        assert!(located.fold_line.approx_eq(&fold.line));
        check_instruction(&construction.sentence()).unwrap_or_else(|e| panic!("{e}"));
        found += 1;

        // The reference produces the fold: folding along it lands where the
        // classic's own fold landed.
        let mut along = fold.clone();
        along.line = located.fold_line;
        let landed = state
            .fold(&along)
            .unwrap_or_else(|e| panic!("kite step {i}: {e:?}"))
            .state;
        same_form(&landed, &kite.path[i + 1], Mode::Search)
            .unwrap_or_else(|e| panic!("kite step {i}: {e}"));
    }
    assert!(found >= 1, "no kite fold had a clean reference");

    // The first fold of the kite base brings the bottom edge to the diagonal,
    // which an earlier step precreased: an edge onto a crease.
    let Some(support::ClassicOp::Fold { fold }) = kite.ops.get(1) else {
        panic!("the second operation is a fold");
    };
    let located = find_reference(
        &kite.path[1],
        &FoldTarget::Model(fold.line),
        &Taint::default(),
        &mut Lettering::new(),
    )
    .unwrap_or_else(|| panic!("no reference for the first kite fold"));
    let How::Exact { construction } = &located.how else {
        panic!("not exact");
    };
    assert_eq!(construction.axiom(), 3, "{}", construction.sentence());
    assert!(construction.sentence().contains("edge"));
    assert!(construction.sentence().contains("crease"));
}

#[test]
fn a_sheet_target_names_the_same_fold_as_its_model_line() {
    let kite = kite();
    let state = &kite.path[1];
    let Some(support::ClassicOp::Fold { fold }) = kite.ops.get(1) else {
        panic!("the second operation is a fold");
    };
    let a = fold.line.point_at(0.0);
    let b = fold.line.point_at(0.5);
    let by_sheet = find_reference(
        state,
        &FoldTarget::Sheet { a, b },
        &Taint::default(),
        &mut Lettering::new(),
    )
    .unwrap_or_else(|| panic!("no reference"));
    assert!(by_sheet.fold_line.approx_eq(&fold.line));
}

#[test]
fn a_line_with_no_clean_reference_is_none_then_labelled() {
    let kite = kite();
    let state = &kite.path[1];
    let mut lettering = Lettering::new();
    let awkward = FoldTarget::Model(at_angle([0.0, 0.0], 17.0));
    assert!(
        find_reference(state, &awkward, &Taint::default(), &mut lettering).is_none(),
        "no construction lands on an angle the model has no mark for"
    );
    let judged = locate(state, &awkward, &Taint::default(), 3.0, &mut lettering)
        .unwrap_or_else(|| panic!("the line is on the paper"));
    assert_eq!(judged.how, How::ByEye);
    assert!(judged.fold_line.approx_eq(&at_angle([0.0, 0.0], 17.0)));

    let near = FoldTarget::Model(at_angle([0.0, 0.0], 22.0));
    let judged = judge_on_folded(state, &near, &Taint::default(), 3.0, &mut lettering)
        .unwrap_or_else(|| panic!("the line is on the paper"));
    let How::Approximate {
        construction,
        error_percent,
    } = &judged.how
    else {
        panic!(
            "half a degree off the bisector is approximate: {:?}",
            judged.how
        );
    };
    assert!(
        *error_percent > 0.0 && *error_percent < 3.0,
        "{error_percent}"
    );
    check_instruction(&construction.sentence()).unwrap_or_else(|e| panic!("{e}"));
    assert!(judged.how.accuracy().label().is_some());
    assert!(
        find_reference(state, &near, &Taint::default(), &mut lettering).is_none(),
        "the judgement is never reported as a reference"
    );
}

#[test]
fn a_reference_on_an_inexact_crease_is_not_exact() {
    let kite = kite();
    let state = &kite.path[1];
    let Some(support::ClassicOp::Fold { fold }) = kite.ops.get(1) else {
        panic!("the second operation is a fold");
    };
    let target = FoldTarget::Model(fold.line);
    let mut lettering = Lettering::new();
    assert!(find_reference(state, &target, &Taint::default(), &mut lettering).is_some());

    // The diagonal the reference rests on, made by eye: nothing on it counts.
    let by_eye = plan_of(&[line([0.0, 0.0], [1.0, 0.7])]);
    assert_eq!(
        Taint::of(&by_eye),
        Taint::new(vec![by_eye.steps()[0].segment]),
        "a plan's inexact creases are the taint"
    );
    assert_eq!(
        Taint::of(&plan_of(&[line([0.0, 0.0], [1.0, 1.0])])),
        Taint::default()
    );
    let diagonal = [[0.0, 0.0], [1.0, 1.0]];
    let taint = Taint::new(vec![diagonal]);
    assert!(
        find_reference(state, &target, &taint, &mut lettering).is_none(),
        "an exact reference cannot rest on a crease made by eye"
    );
    let judged = locate(state, &target, &taint, 3.0, &mut lettering)
        .unwrap_or_else(|| panic!("the line is on the paper"));
    assert!(!judged.how.is_exact(), "{:?}", judged.how);
}

#[test]
fn a_flat_square_with_a_centre_crease_finds_the_quarter() {
    let square = support::square();
    let centre = PlainFold::new(
        Line::new([1.0, 0.0], 0.5).unwrap_or_else(|| panic!("no line")),
        Side::Positive,
        Direction::Valley,
    );
    let state: State = square
        .precrease(&centre)
        .unwrap_or_else(|e| panic!("{e:?}"))
        .state;
    let quarter = Line::new([1.0, 0.0], 0.25).unwrap_or_else(|| panic!("no line"));
    let located = find_reference(
        &state,
        &FoldTarget::Model(quarter),
        &Taint::default(),
        &mut Lettering::new(),
    )
    .unwrap_or_else(|| panic!("no reference for the quarter"));
    let How::Exact { construction } = &located.how else {
        panic!("not exact");
    };
    eprintln!("quarter: {}", construction.sentence());
    assert!(matches!(construction.axiom(), 2 | 3));
    assert!(located.fold_line.approx_eq(&quarter));
}

fn axiom_of(construction: &Construction) -> Axiom {
    let inputs = construction.inputs();
    let p = |i: usize| {
        inputs[i]
            .at()
            .unwrap_or_else(|| panic!("input {i} is not a point"))
    };
    let m = |i: usize| {
        let [a, b] = inputs[i]
            .segment()
            .unwrap_or_else(|| panic!("input {i} is not a line"));
        SheetSegment::new(a, b)
    };
    match construction.axiom() {
        1 => Axiom::O1 { p: p(0), q: p(1) },
        2 => Axiom::O2 { p: p(0), q: p(1) },
        3 => Axiom::O3 { m1: m(0), m2: m(1) },
        4 => Axiom::O4 { p: p(0), m: m(1) },
        5 => Axiom::O5 {
            pivot: p(0),
            p: p(1),
            m1: m(2),
        },
        6 => Axiom::O6 {
            p1: p(0),
            m1: m(1),
            p2: p(2),
            m2: m(3),
        },
        _ => Axiom::O7 {
            p: p(0),
            m1: m(1),
            m2: m(2),
        },
    }
}

/// The engine makes every exact step as worded: from a blank sheet, the
/// construction yields a fold along the step's line, and that fold lands.
fn replays_on_the_engine(plan: &CreasingPlan) -> usize {
    let mut state = support::square();
    let mut made = 0;
    for step in plan.steps() {
        let How::Exact { construction } = &step.how else {
            continue;
        };
        let axiom = axiom_of(construction);
        let candidates = state
            .axiom_candidates(&axiom)
            .unwrap_or_else(|e| panic!("step {}: {e:?}", step.id.0));
        let candidate = candidates
            .iter()
            .find(|c| c.line.approx_eq(&step.line))
            .unwrap_or_else(|| {
                panic!(
                    "step {} ({}): the engine's folds {:?} miss {:?}",
                    step.id.0,
                    construction.sentence(),
                    candidates.iter().map(|c| c.line).collect::<Vec<_>>(),
                    step.line
                )
            });
        let sides = candidate
            .side
            .map_or(vec![Side::Positive, Side::Negative], |s| vec![s]);
        let landed = sides.into_iter().find_map(|side| {
            state
                .precrease(&PlainFold::new(step.line, side, Direction::Valley))
                .ok()
        });
        state = landed
            .unwrap_or_else(|| panic!("step {}: the fold along it does not land", step.id.0))
            .state;
        made += 1;
    }
    made
}

#[test]
fn the_engine_makes_every_exact_step_as_worded() {
    let thirds = plan_of(&[
        line([0.0, 0.0], [1.0, 1.0]),
        line([0.0, 1.0], [0.5, 0.0]),
        line([1.0 / 3.0, 0.0], [1.0 / 3.0, 1.0]),
    ]);
    assert_eq!(replays_on_the_engine(&thirds), 4);
    let plan = plan_precreases(unit(), &kabuto_lines(), &PrecreaseOptions::default())
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(replays_on_the_engine(&plan), 14);
}

/// Every lettered point a step names was put on the paper by an earlier step.
fn letters_are_defined_before_use(plan: &CreasingPlan) {
    let letters_in = |text: &str| -> Vec<String> {
        let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).collect();
        words
            .windows(2)
            .filter(|pair| pair[0] == "point" && pair[1].chars().all(char::is_alphanumeric))
            .filter(|pair| pair[1].chars().next().is_some_and(char::is_uppercase))
            .map(|pair| pair[1].to_string())
            .collect()
    };
    let mut defined: Vec<String> = Vec::new();
    for step in plan.steps() {
        let Some(text) = plan.instruction(step.id) else {
            continue;
        };
        let (used, introduced) = match text.find(" Call ") {
            Some(at) => (&text[..at], &text[at..]),
            None => (text.as_str(), ""),
        };
        for letter in letters_in(used) {
            assert!(
                defined.contains(&letter),
                "step {} names point {letter} before any step puts it on the paper: {text}",
                step.id.0
            );
        }
        defined.extend(letters_in(introduced));
    }
}

#[test]
fn a_lettered_point_is_introduced_before_it_is_used() {
    let thirds = plan_of(&[
        line([0.0, 0.0], [1.0, 1.0]),
        line([0.0, 1.0], [0.5, 0.0]),
        line([1.0 / 3.0, 0.0], [1.0 / 3.0, 1.0]),
    ]);
    let second = thirds
        .instruction(StepId(2))
        .unwrap_or_else(|| panic!("no instruction"));
    assert!(
        second.contains("pinch") && second.contains("Call that point A"),
        "{second}"
    );
    letters_are_defined_before_use(&thirds);
    let plan = plan_precreases(unit(), &kabuto_lines(), &PrecreaseOptions::default())
        .unwrap_or_else(|e| panic!("{e}"));
    letters_are_defined_before_use(&plan);
}

/// Two creases one construction makes (its two roots) are mirror images, and
/// their words must tell them apart: the kabuto's diagonals from the middle
/// of the bottom edge, each the bottom edge folded onto the centre crease.
#[test]
fn mirror_creases_of_one_construction_have_different_words() {
    let plan = plan_of(&[
        line([0.5, 0.0], [0.5, 1.0]),
        line([0.5, 0.0], [0.0, 0.5]),
        line([0.5, 0.0], [1.0, 0.5]),
    ]);
    eprintln!("{}", describe(&plan));
    let words: Vec<String> = plan
        .steps()
        .iter()
        .map(|s| {
            let description = s.description.as_ref().map(|d| d.sentence());
            format!(
                "{} {}",
                plan.instruction(s.id).unwrap_or_default(),
                description.unwrap_or_default()
            )
        })
        .collect();
    for (i, a) in words.iter().enumerate() {
        for b in &words[i + 1..] {
            assert_ne!(a, b, "two different creases share their words");
        }
    }
    assert!(
        words
            .iter()
            .any(|w| w.contains("so the crease runs from the bottom edge to the left edge")),
        "{words:?}"
    );
    plan.validate().unwrap_or_else(|e| panic!("{e}"));
}
