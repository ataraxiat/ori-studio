use oristudio_fold::StartSide;
use oristudio_fold::anchor::SheetSegment;
use oristudio_sequence::digest::StateRef;
use oristudio_sequence::guided::{Area, SUGGESTED_ORDER, WorkingOrder};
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
        kind.clone(),
        support::op_for(&kind),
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
        support::locating_for(&kind),
    )
    .unwrap_or_else(|e| panic!("{e}"))
}

fn plan() -> Plan {
    Plan {
        version: PLAN_VERSION,
        tool_version: "0.0.0".to_string(),
        engine_version: 9,
        input_hash: "ab".repeat(32),
        order: vec![0, 2],
        status: PlanStatus::CollapseThenMoves,
        start: StartSide::Front,
        creasing: None,
        flat_lines: Vec::new(),
        steps: vec![
            step(StepKind::Precrease { exact: true }),
            step(StepKind::Precrease { exact: false }),
            step(StepKind::Base {
                base: KnownBase::Preliminary,
            }),
            step(StepKind::GuidedCollapse { order: None }),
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
            unresolved_creases: 0,
            time_ms: 12,
            states_searched: 340,
            stop_reason: StopReason::Complete,
        },
        stop: None,
        refusal: None,
        judgement_folds: Vec::new(),
        failure: None,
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
    let built: StepKind = serde_json::from_value(kind.clone()).expect("a step kind");
    let mut step = json!({
        "proof": proof,
        "op": support::op_for(&built),
        "locating": support::locating_for(&built),
        "before": state("a"),
        "after": state("b"),
        "creases": [],
        "references": [],
    });
    if let Some(label) = support::locating_for(&built).and_then(|l| l.label()) {
        step["label"] = json!(label);
    }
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

fn order() -> WorkingOrder {
    let area = |vertex, mirror, reach| Area {
        vertex,
        mirror,
        reach,
        creases: vec![SheetSegment::new(vertex, [0.5, 0.5])],
    };
    WorkingOrder {
        note: SUGGESTED_ORDER.to_string(),
        areas: vec![
            area([0.5, 0.5], None, Some(0)),
            area([0.25, 0.25], Some(2), Some(1)),
            area([0.75, 0.75], Some(1), Some(1)),
        ],
    }
}

fn collapse_with(order: WorkingOrder) -> Result<Step, String> {
    let kind = StepKind::GuidedCollapse { order: Some(order) };
    Step::new(
        kind.clone(),
        support::op_for(&kind),
        state("a"),
        state("b"),
        Vec::new(),
        Vec::new(),
        None,
    )
}

#[test]
fn a_collapse_step_written_without_an_order_still_reads() {
    let old = wire(json!({"kind": "guided_collapse"}), "guidance");
    assert!(old.get("order").is_none());
    let step: Step = serde_json::from_value(old).expect("an older plan's collapse");
    assert_eq!(step.kind(), &StepKind::GuidedCollapse { order: None });
}

#[test]
fn a_collapse_step_keeps_its_working_order_through_json() {
    let step = collapse_with(order()).expect("a well-formed order");
    let value = serde_json::to_value(&step).expect("serialize");
    assert_eq!(value["kind"], "guided_collapse");
    assert_eq!(value["order"]["note"], SUGGESTED_ORDER);
    assert_eq!(value["order"]["areas"][1]["mirror"], 2);
    assert!(value["order"]["areas"][0]["mirror"].is_null());
    let back: Step = serde_json::from_value(value).expect("deserialize");
    assert_eq!(back, step);
}

#[test]
fn a_working_order_that_contradicts_itself_is_refused() {
    let mut other_note = order();
    other_note.note = "Do it in any order.".to_string();
    let mut out_of_range = order();
    out_of_range.areas[1].mirror = Some(7);
    let mut one_way = order();
    one_way.areas[2].mirror = None;
    let mut own_mirror = order();
    own_mirror.areas[0].mirror = Some(0);
    let mut apart = order();
    apart.areas.insert(1, apart.areas[0].clone());
    for (name, bad) in [
        ("another sentence", other_note),
        ("a mirror that is no area", out_of_range),
        ("a mirror that is not mutual", one_way),
        ("an area its own mirror", own_mirror),
        ("a pair not side by side", apart),
    ] {
        assert!(collapse_with(bad.clone()).is_err(), "{name} was built");
        let mut value =
            serde_json::to_value(collapse_with(order()).expect("well-formed")).expect("serialize");
        value["order"] = serde_json::to_value(&bad).expect("serialize");
        assert!(
            serde_json::from_value::<Step>(value).is_err(),
            "{name} was read"
        );
    }
}
