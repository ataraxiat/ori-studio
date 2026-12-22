use oristudio_sequence::digest::StateRef;
use oristudio_sequence::plan::{
    CreaseChange, CreaseRef, FinalProof, KnownBase, MoveFamily, PLAN_VERSION, Plan, PlanStatus,
    Proof, Reference, ReferenceKind, Step, StepKind, StopReason, Summary,
};
use serde_json::{Value, json};

mod support;

fn state(tag: &str) -> StateRef {
    StateRef {
        digest: tag.repeat(8),
        mountains: 3,
        valleys: 4,
        faces: 9,
    }
}

fn step(kind: StepKind) -> Step {
    Step::new(
        kind,
        "State::fold",
        state("a"),
        state("b"),
        vec![CreaseRef {
            from: [0.0, 0.5],
            to: [1.0, 0.5],
            change: CreaseChange::Made,
        }],
        vec![Reference {
            kind: ReferenceKind::Edge,
            name: "the bottom edge".to_string(),
        }],
    )
}

fn plan() -> Plan {
    Plan {
        version: PLAN_VERSION,
        tool_version: "0.0.0".to_string(),
        engine_version: 9,
        input_hash: "ab".repeat(32),
        order: vec![0, 2],
        status: PlanStatus::CollapseThenMoves,
        steps: vec![
            step(StepKind::Precrease { exact: true }),
            step(StepKind::Precrease { exact: false }),
            step(StepKind::Base {
                base: KnownBase::Preliminary,
            }),
            step(StepKind::GuidedCollapse),
            step(StepKind::Move {
                family: MoveFamily::Petal,
            }),
            step(StepKind::Repeat { of: 4, copies: 3 }),
            step(StepKind::TurnOver),
        ],
        summary: Summary {
            folded_creases: 20,
            by_moves: 4,
            by_bases: 8,
            by_collapse: 6,
            final_proof: FinalProof::Passed,
            time_ms: 12,
            states_searched: 340,
            stop_reason: StopReason::Complete,
        },
        refusal: None,
    }
}

#[test]
fn a_plan_survives_json() {
    let plan = plan();
    let text = serde_json::to_string_pretty(&plan).expect("serialize");
    let back: Plan = serde_json::from_str(&text).expect("deserialize");
    assert_eq!(back, plan);
}

#[test]
fn every_step_writes_the_proof_its_kind_allows() {
    let value = serde_json::to_value(plan()).expect("serialize");
    let proofs: Vec<(String, String)> = value["steps"]
        .as_array()
        .expect("steps")
        .iter()
        .map(|s| {
            (
                s["kind"].as_str().expect("kind").to_string(),
                s["proof"].as_str().expect("proof").to_string(),
            )
        })
        .collect();
    let proofs: Vec<(&str, &str)> = proofs
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    assert_eq!(
        proofs,
        vec![
            ("precrease", "replayed"),
            ("precrease", "judgement"),
            ("base", "replayed"),
            ("guided_collapse", "guidance"),
            ("move", "replayed"),
            ("repeat", "replayed"),
            ("turn_over", "replayed"),
        ]
    );
}

fn wire(kind: Value, proof: &str) -> Value {
    let mut step = json!({
        "proof": proof,
        "operation": "State::fold",
        "before": state("a"),
        "after": state("b"),
        "creases": [],
        "references": [],
    });
    step.as_object_mut()
        .expect("object")
        .extend(kind.as_object().expect("object").clone());
    step
}

#[test]
fn a_move_cannot_be_read_back_as_guidance() {
    let bad = wire(json!({"kind": "move", "family": "petal"}), "guidance");
    let error = serde_json::from_value::<Step>(bad).expect_err("a move is replayed");
    assert!(error.to_string().contains("Replayed"), "{error}");
}

#[test]
fn a_collapse_cannot_be_read_back_as_replayed() {
    let bad = wire(json!({"kind": "guided_collapse"}), "replayed");
    let error = serde_json::from_value::<Step>(bad).expect_err("a collapse is guidance");
    assert!(error.to_string().contains("Guidance"), "{error}");
}

#[test]
fn a_precrease_by_eye_cannot_claim_a_replay() {
    let bad = wire(json!({"kind": "precrease", "exact": false}), "replayed");
    assert!(serde_json::from_value::<Step>(bad).is_err());
    let good = wire(json!({"kind": "precrease", "exact": false}), "judgement");
    let step: Step = serde_json::from_value(good).expect("by eye is judgement");
    assert_eq!(step.proof(), Proof::Judgement);
}

#[test]
fn the_stub_plans_nothing_and_says_so() {
    use oristudio_sequence::fold_input::read_fold;
    use oristudio_sequence::forms::{DEFAULT_ORDERS, FormSet};
    use oristudio_sequence::sequencer::{Limits, plan};

    let pattern = read_fold(&support::kabuto_fixture()).expect("kabuto");
    let set = FormSet::enumerate(&pattern, DEFAULT_ORDERS, &Default::default()).expect("forms");
    let form = set.form(0).expect("first order");
    let planned = plan(&form, &Limits::default(), &support::StepClock::new());
    assert_eq!(planned.status, PlanStatus::Failed);
    assert_eq!(planned.summary.stop_reason, StopReason::NotImplemented);
    assert!(planned.steps.is_empty());
    assert_eq!(planned.summary.folded_creases, 20);
    assert_eq!(planned.summary.explained(), 0);
    assert_eq!(planned.summary.unexplained(), 20);
    assert_eq!(planned.order, form.choice);
    assert_eq!(planned.input_hash, pattern.hash);
    assert_eq!(planned.engine_version, oristudio_fold::FOLD_ENGINE_VERSION);
}
