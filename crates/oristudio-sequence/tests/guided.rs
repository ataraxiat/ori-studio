//! Spec 6.4: the guided collapse, and spec 9's rule that a collapse never
//! counts as a named move.

use oristudio_fold::{CompletionLimits, CreaseKind, Letter};
use oristudio_sequence::digest::StateRef;
use oristudio_sequence::equality::{Mode, runs, same_form};
use oristudio_sequence::fold_input::read_fold;
use oristudio_sequence::forms::FormSet;
use oristudio_sequence::guided::{SUGGESTED_ORDER, guided_collapse};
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
    assert_eq!(StepKind::GuidedCollapse.proof(), Proof::Guidance);
    let target = kabuto_forms()
        .form(0)
        .unwrap_or_else(|e| panic!("{e}"))
        .state;
    let step = guided_collapse(&target, CAP, &CompletionLimits::default())
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(step.op.family(), None);
    let collapse = Step::new(
        StepKind::GuidedCollapse,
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
