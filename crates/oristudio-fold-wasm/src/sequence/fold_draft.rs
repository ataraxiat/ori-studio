//! A plan as a Fold sequence (`implementation-plans/make-instructions.md`,
//! section 5, "Fold sequence"): each `PlanOp` written as the Fold document
//! stores a step, read back by the bridge's own reader, applied through
//! `Bridge::apply` on a scratch bridge, and the state it lands compared with
//! the plan step's `after`, and with the plan's own operation applied to the
//! same state. `after` leaves out crease marks (`digest.rs`), so the second
//! comparison is what holds a partial precrease's mark to the plan's. The
//! first step that does not land both refuses the whole draft, so a partial
//! sequence is never offered as a whole one.
//!
//! A plan names everything by the sheet, as the document does, so most of a
//! step is copied across. Only what the document stores in the parent's
//! model frame is resolved in the state the draft has reached: a squash's
//! target and a rabbit ear's emergent ray (a plan's `Heading`), the
//! openings and the pocket, which the document stores as the engine does
//! ("above" in the model frame, a plan's as the viewer sees it), and a
//! petal fold's crease, which the document names by a point on it.

use std::collections::BTreeSet;

use oristudio_fold::canonical::canonical_keys;
use oristudio_fold::{Direction, Seed, StartSide, State, TurnAxis};
use oristudio_geometry::Line;
use oristudio_sequence::digest::StateRef;
use oristudio_sequence::plan::Plan;
use oristudio_sequence::plan_op::{EngineOp, PetalLine, PlanOp, Through};
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::bridge::Bridge;
use crate::io::{AdoptedPaper, Collapse};
use crate::keys::op_from_json;
use crate::wire::{Choices, Outcome, Paper, SeedInput};

/// The Fold sequence a plan replays as: its sheet, and one step per plan
/// step, each as the document stores it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FoldDraft {
    pub paper: DraftPaper,
    pub steps: Vec<DraftStep>,
}

/// `FoldPaper`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftPaper {
    pub shape: AdoptedPaper,
    pub start_side: StartSide,
}

/// One Fold step: the plan step it replays (an index into the plan's
/// `steps`), its `op` and, for a compound fold, its `choices`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftStep {
    pub plan_step: usize,
    pub op: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub choices: Option<Value>,
}

/// Why no draft: the plan step (an index into its `steps`) whose replay did
/// not land the state the plan says, and how.
#[derive(Debug, Clone, PartialEq, Serialize, thiserror::Error)]
#[error("step {step}: {reason}")]
pub struct DraftRefused {
    pub step: usize,
    pub reason: String,
}

/// `plan` as a Fold sequence on `paper`, or the first step that does not
/// replay to its `after`.
pub fn fold_draft(plan: &Plan, paper: &AdoptedPaper) -> Result<FoldDraft, DraftRefused> {
    let mut bridge = Bridge::new();
    let made = bridge.sheet(&Paper {
        shape: paper.paper_shape(),
        start_side: plan.start,
    });
    let mut at = match made {
        Outcome::Ok(sheet) => sheet.state,
        Outcome::Refused(refusal) => {
            return Err(DraftRefused {
                step: 0,
                reason: format!("the Fold engine refuses the sheet ({})", refusal.code()),
            });
        }
    };
    let mut steps = Vec::with_capacity(plan.steps.len());
    for (index, step) in plan.steps.iter().enumerate() {
        let refused = |reason: String| DraftRefused {
            step: index,
            reason,
        };
        let parent = bridge
            .flat_state(at)
            .map_err(|error| refused(error.to_string()))?;
        let stored = stored_step(step.op(), parent).map_err(refused)?;
        let expected = step.op().apply(parent).map_err(|refusal| {
            refused(format!("the plan's step does not apply here: {refusal}"))
        })?;
        let op = op_from_json(stored.op.clone())
            .map_err(|error| refused(format!("the Fold engine cannot read the step: {error}")))?;
        let choices: Choices = match &stored.choices {
            Some(choices) => serde_json::from_value(choices.clone()).map_err(|error| {
                refused(format!("the Fold engine cannot read the choices: {error}"))
            })?,
            None => Choices::default(),
        };
        let landed = match bridge.apply(at, &op, &choices) {
            Ok(Outcome::Ok(applied)) => applied.state,
            Ok(Outcome::Refused(refusal)) => {
                return Err(refused(format!(
                    "the Fold engine refuses the step ({})",
                    refusal.code()
                )));
            }
            Err(error) => return Err(refused(error.to_string())),
        };
        let state = bridge
            .flat_state(landed)
            .map_err(|error| refused(error.to_string()))?;
        if StateRef::of(state) != *step.after() {
            return Err(refused(
                "the Fold engine lands another state than the plan says".to_string(),
            ));
        }
        if keys(state) != keys(&expected) {
            return Err(refused(
                "the Fold step lands another state than the plan's own operation".to_string(),
            ));
        }
        steps.push(DraftStep {
            plan_step: index,
            op: stored.op,
            choices: stored.choices,
        });
        at = landed;
    }
    Ok(FoldDraft {
        paper: DraftPaper {
            shape: paper.clone(),
            start_side: plan.start,
        },
        steps,
    })
}

/// A step as the document stores it.
struct Stored {
    op: Value,
    choices: Option<Value>,
}

/// `op` as the document stores it on `parent`, the state before it.
fn stored_step(op: &PlanOp, parent: &State) -> Result<Stored, String> {
    let engine = op
        .resolve(parent)
        .map_err(|refusal| format!("the plan's step does not apply here: {refusal}"))?;
    let plain = |op: Value| Stored { op, choices: None };
    Ok(match (op, &engine) {
        (
            PlanOp::Fold {
                line,
                toward,
                direction,
                seed,
                ..
            },
            EngineOp::Fold(fold),
        ) => {
            if fold.placement != Default::default() {
                return Err(
                    "a plain fold tucked over or under a layer, which a Fold step cannot store"
                        .to_string(),
                );
            }
            plain(json!({
                "kind": direction_kind(*direction),
                "line": free(line),
                "moving": toward,
                "seed": seed_input(seed),
            }))
        }
        (
            PlanOp::Precrease {
                line,
                toward,
                direction,
                seed,
                extent,
                ..
            },
            _,
        ) => {
            let mut op = json!({
                "kind": "precrease",
                "line": free(line),
                "direction": direction,
                "moving": toward,
                "seed": seed_input(seed),
            });
            let point = |at: &[f64; 2]| json!({ "kind": "point", "at": at });
            let extent = match extent {
                oristudio_fold::Extent::Whole => None,
                oristudio_fold::Extent::Segment { from, to } => {
                    Some(json!({ "kind": "segment", "from": point(from), "to": point(to) }))
                }
                oristudio_fold::Extent::Pinch { at, length } => {
                    Some(json!({ "kind": "pinch", "at": point(at), "length": length }))
                }
            };
            if let Some(extent) = extent {
                op["extent"] = extent;
            }
            plain(op)
        }
        (PlanOp::TurnOver, _) => plain(json!({ "kind": "turn", "axis": TurnAxis::Vertical })),
        (PlanOp::Rotate { angle }, _) => {
            plain(json!({ "kind": "rotate", "rotate": rotation(*angle)? }))
        }
        (
            PlanOp::Reverse {
                line,
                tip,
                anchor,
                kind,
                ..
            },
            EngineOp::Reverse(_, choices),
        ) => Stored {
            op: json!({
                "kind": match kind {
                    oristudio_fold::ReverseKind::Inside => "inside-reverse",
                    oristudio_fold::ReverseKind::Outside => "outside-reverse",
                },
                "line": free(line),
                "moving": tip,
                "seed": seed_input(anchor),
            }),
            choices: stored_choices(&[
                ("opening", nonempty(&choices.openings)),
                ("completion", choices.order.as_ref().map(to_value)),
            ]),
        },
        (
            PlanOp::Crimp {
                first,
                second,
                tip,
                anchor,
                kind,
                ..
            },
            EngineOp::Crimp(_, choices),
        ) => Stored {
            op: json!({
                "kind": "crimp",
                "line": free(first),
                "second": free(second),
                "crimp": kind,
                "moving": tip,
                "seed": seed_input(anchor),
            }),
            choices: stored_choices(&[
                ("opening", nonempty(&choices.openings)),
                ("completion", choices.order.as_ref().map(to_value)),
            ]),
        },
        (
            PlanOp::Tuck {
                line,
                toward,
                direction,
                seed,
                target,
                additional_targets,
                ..
            },
            EngineOp::Tuck(_, choices),
        ) => {
            let mut op = json!({
                "kind": "tuck",
                "line": free(line),
                "direction": direction,
                "moving": toward,
                "seed": seed_input(seed),
                "target": target,
            });
            if !additional_targets.is_empty() {
                op["additionalTargets"] = json!(additional_targets);
            }
            Stored {
                op,
                choices: stored_choices(&[("completion", choices.order.as_ref().map(to_value))]),
            }
        }
        (
            PlanOp::Sink {
                line,
                tip,
                anchor,
                kind,
                ..
            },
            EngineOp::Sink(_, choices),
        ) => Stored {
            op: json!({
                "kind": match kind {
                    oristudio_fold::SinkKind::Open => "open-sink",
                    oristudio_fold::SinkKind::Closed => "closed-sink",
                },
                "line": free(line),
                "moving": tip,
                "seed": seed_input(anchor),
            }),
            choices: stored_choices(&[
                (
                    "pocket",
                    choices
                        .pocket
                        .as_ref()
                        .map(|pocket| json!([pocket.above, pocket.below])),
                ),
                ("completion", choices.order.as_ref().map(to_value)),
            ]),
        },
        (
            PlanOp::Squash {
                flap,
                direction,
                hinge,
                opening,
                ..
            },
            EngineOp::Squash(squash, choices),
        ) => {
            let mut op = json!({ "kind": "squash", "flap": flap, "direction": direction });
            if let Some(target) = squash.target {
                op["target"] = json!(target);
            }
            if let Some(hinge) = hinge {
                op["hinge"] = json!({ "line": free(hinge) });
            }
            if let Some(opening) = opening {
                op["opening"] = json!(opening);
            }
            Stored {
                op,
                choices: stored_choices(&[(
                    "completion",
                    choices.completion.as_ref().map(to_value),
                )]),
            }
        }
        (
            PlanOp::Petal {
                hinge,
                petal,
                direction,
                ..
            },
            EngineOp::Petal(fold, choices),
        ) => {
            let mut op = json!({ "kind": "petal", "petal": petal, "direction": direction });
            match (hinge, &fold.hinge) {
                (PetalLine::Ends { from, to }, _) => op["ends"] = json!([from, to]),
                (PetalLine::Crease { .. }, oristudio_fold::PetalHinge::Crease { line }) => {
                    op["crease"] = json!(crease_on(parent, line)?);
                }
                (PetalLine::Crease { .. }, oristudio_fold::PetalHinge::Points { .. }) => {
                    return Err("a petal fold's crease resolved to two points".to_string());
                }
            }
            Stored {
                op,
                choices: stored_choices(&[(
                    "completion",
                    choices.completion.as_ref().map(to_value),
                )]),
            }
        }
        (
            PlanOp::RabbitEar {
                corners,
                layers,
                stayer,
                direction,
                ..
            },
            EngineOp::RabbitEar(ear, choices),
        ) => Stored {
            op: json!({
                "kind": "rabbit-ear",
                "corners": corners,
                "emergent": ear.emergent,
                "seed": seed_input(layers),
                "stayer": stayer,
                "direction": direction,
            }),
            choices: stored_choices(&[("completion", choices.completion.as_ref().map(to_value))]),
        },
        (
            PlanOp::Collapse {
                named,
                held_at,
                order,
            },
            _,
        ) => {
            let order_json = serde_json::to_string(order).map_err(|error| error.to_string())?;
            let mut op = to_value(&Collapse::of(named, *held_at, order_json));
            op["kind"] = json!("collapse");
            plain(op)
        }
        (op, _) => {
            return Err(format!(
                "the plan's {} step resolved to another kind of operation",
                op_name(op)
            ));
        }
    })
}

fn keys(state: &State) -> BTreeSet<String> {
    canonical_keys(state).into_iter().collect()
}

fn direction_kind(direction: Direction) -> &'static str {
    match direction {
        Direction::Valley => "valley",
        Direction::Mountain => "mountain",
    }
}

/// `FoldLineInput` through the images of a line's two sheet points.
fn free(line: &Through) -> Value {
    json!({ "via": "free", "through": [line.a, line.b] })
}

fn seed_input(seed: &Seed) -> Value {
    to_value(&SeedInput::from(seed))
}

fn to_value(value: &impl Serialize) -> Value {
    serde_json::to_value(value).unwrap_or(Value::Null)
}

fn nonempty<T: Serialize>(items: &[T]) -> Option<Value> {
    (!items.is_empty()).then(|| to_value(&items))
}

/// The choices present, by their document keys, or none.
fn stored_choices(entries: &[(&str, Option<Value>)]) -> Option<Value> {
    let map: Map<String, Value> = entries
        .iter()
        .filter_map(|(key, value)| Some((key.to_string(), value.clone()?)))
        .collect();
    (!map.is_empty()).then_some(Value::Object(map))
}

/// `TurnRotation` for a turn of `angle` radians, counter-clockwise: the
/// shorter way round, by a preset part of a turn where it is one.
fn rotation(angle: f64) -> Result<Value, String> {
    let wrapped =
        (angle + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
    let turn = if wrapped <= -std::f64::consts::PI + 1e-12 {
        std::f64::consts::PI
    } else {
        wrapped
    };
    let degrees = turn.abs().to_degrees();
    if degrees.is_nan() || degrees <= 1e-9 {
        return Err("a rotation by no angle, which a Fold step cannot store".to_string());
    }
    let direction = if turn > 0.0 { "ccw" } else { "cw" };
    let preset = [(45.0, "eighth"), (90.0, "quarter"), (180.0, "half")]
        .into_iter()
        .find(|(at, _)| (degrees - at).abs() < 1e-9);
    Ok(match preset {
        Some((_, amount)) => json!({ "amount": amount, "direction": direction }),
        None => json!({ "amount": "degrees", "degrees": degrees, "direction": direction }),
    })
}

/// A sheet point inside a crease of `state` along `line`: how the document
/// names a petal fold's precreased hinge.
fn crease_on(state: &State, line: &Line) -> Result<[f64; 2], String> {
    state
        .creases()
        .iter()
        .filter(|crease| {
            state
                .crease_line(crease.id)
                .is_some_and(|l| l.approx_eq(line))
        })
        .map(|crease| {
            let [a, b] = crease.vertices.map(|v| state.vertices()[v.0 as usize]);
            [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]
        })
        .next()
        .ok_or_else(|| "no crease lies on the petal fold's hinge".to_string())
}

fn op_name(op: &PlanOp) -> &'static str {
    match op {
        PlanOp::Fold { .. } => "fold",
        PlanOp::Precrease { .. } => "precrease",
        PlanOp::TurnOver => "turn over",
        PlanOp::Rotate { .. } => "rotate",
        PlanOp::Reverse { .. } => "reverse",
        PlanOp::Crimp { .. } => "crimp",
        PlanOp::Tuck { .. } => "tuck",
        PlanOp::Sink { .. } => "sink",
        PlanOp::Squash { .. } => "squash",
        PlanOp::Petal { .. } => "petal",
        PlanOp::RabbitEar { .. } => "rabbit ear",
        PlanOp::Collapse { .. } => "collapse",
    }
}
