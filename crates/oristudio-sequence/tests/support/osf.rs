//! The Fold workspace's stored steps (`.osf`) as plan operations, for the op
//! kinds `frog-lily.osf` uses. Each step is resolved on the state before it
//! with the engine's own anchored fold, then named by the sheet.

use oristudio_fold::{
    AnchoredFold, Axiom, Direction, Extent, FoldLine, PetalFold, PetalHinge, Seed, SheetSegment,
    Squash, State, VertexChoices,
};
use oristudio_geometry::Line;
use oristudio_sequence::plan_op::{EngineOp, PlanOp};
use serde_json::Value;

type Point = [f64; 2];

pub fn steps(osf: &Value) -> &Vec<Value> {
    osf["workspace"]["foldSequences"][0]["steps"]
        .as_array()
        .unwrap_or_else(|| panic!("no fold sequence"))
}

/// The engine's request for one stored step on `state`.
pub fn engine_op(state: &State, step: &Value) -> EngineOp {
    let op = &step["op"];
    let kind = op["kind"].as_str().unwrap_or_default();
    let direction = |value: &Value| match value.as_str() {
        Some("mountain") => Direction::Mountain,
        _ => Direction::Valley,
    };
    match kind {
        "valley" | "mountain" | "precrease" => {
            let seen = if kind == "precrease" {
                direction(&op["direction"])
            } else {
                direction(&op["kind"])
            };
            let anchored = AnchoredFold::new(fold_line(&op["line"], &step["choices"]), seen)
                .with_seed(seed(&op["seed"]));
            let fold = state
                .resolve_anchored(&anchored)
                .unwrap_or_else(|e| panic!("step {}: {e}", step["id"]))
                .fold;
            if kind == "precrease" {
                EngineOp::Precrease(fold, Extent::Whole)
            } else {
                EngineOp::Fold(fold)
            }
        }
        "squash" => EngineOp::Squash(
            Squash {
                flap: point(&op["flap"]),
                target: None,
                direction: direction(&op["direction"]),
                hinge: None,
                opening: None,
            },
            VertexChoices::default(),
        ),
        "petal" => {
            let [from, to] = [0, 1].map(|i| {
                state
                    .resolve_point(point(&op["ends"][i]))
                    .unwrap_or_else(|| panic!("petal end off the paper"))
            });
            EngineOp::Petal(
                PetalFold {
                    hinge: PetalHinge::Points { from, to },
                    petal: point(&op["petal"]),
                    direction: direction(&op["direction"]),
                },
                VertexChoices::default(),
            )
        }
        "turn" => EngineOp::TurnOver,
        other => panic!("op kind {other} is not read here"),
    }
}

/// Every stored step as a plan operation, each resolved and named on the
/// state the steps before it land, with those states.
pub fn plan_ops(blank: &State, steps: &[Value]) -> (Vec<PlanOp>, Vec<State>) {
    let mut states = vec![blank.clone()];
    let mut ops = Vec::new();
    for step in steps {
        let state = states.last().unwrap_or(blank);
        let engine = engine_op(state, step);
        let op = PlanOp::name(state, &engine)
            .unwrap_or_else(|e| panic!("step {}: naming: {e}", step["id"]));
        let next = op
            .apply(state)
            .unwrap_or_else(|e| panic!("step {}: {e}", step["id"]));
        ops.push(op);
        states.push(next);
    }
    (ops, states)
}

fn fold_line(line: &Value, choices: &Value) -> FoldLine {
    match line["via"].as_str() {
        Some("free") => FoldLine::Free {
            a: point(&line["through"][0]),
            b: point(&line["through"][1]),
        },
        Some("axiom") => {
            let inputs = line["inputs"]
                .as_array()
                .unwrap_or_else(|| panic!("no axiom inputs"));
            let segment = |v: &Value| SheetSegment::new(point(&v["a"]), point(&v["b"]));
            let axiom = match line["axiom"].as_u64() {
                Some(2) => Axiom::O2 {
                    p: point(&inputs[0]["at"]),
                    q: point(&inputs[1]["at"]),
                },
                Some(3) => Axiom::O3 {
                    m1: segment(&inputs[0]),
                    m2: segment(&inputs[1]),
                },
                other => panic!("axiom {other:?} is not read here"),
            };
            let root: Line = serde_json::from_value(choices["root"].clone())
                .unwrap_or_else(|e| panic!("axiom root: {e}"));
            FoldLine::Axiom { axiom, root }
        }
        other => panic!("line via {other:?} is not read here"),
    }
}

fn seed(seed: &Value) -> Seed {
    match seed["scope"].as_str() {
        Some("flaps") => Seed::Flaps {
            at: seed["at"]
                .as_array()
                .map(|points| points.iter().map(point).collect())
                .unwrap_or_default(),
        },
        _ => Seed::All,
    }
}

fn point(value: &Value) -> Point {
    serde_json::from_value(value.clone()).unwrap_or_else(|e| panic!("a point: {e}"))
}

/// The plain folds (not precreases) among `frog-lily.osf`'s steps 1 to
/// `last`, each from the state the steps before it land.
pub fn frog_lily_plain_steps(last: usize) -> Vec<super::PlainStep> {
    let path = super::repo_root().join("tests/fixtures/cp-instructions/frog-lily.osf");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let osf: Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("frog-lily.osf: {e}"));
    let blank = super::square();
    let stored = steps(&osf);
    let (_, states) = plan_ops(&blank, stored);
    stored
        .iter()
        .take(last)
        .enumerate()
        .filter_map(|(i, step)| match engine_op(&states[i], step) {
            EngineOp::Fold(fold) => {
                let child = states[i]
                    .fold(&fold)
                    .unwrap_or_else(|e| panic!("step {}: {e}", i + 1))
                    .state;
                Some(super::PlainStep {
                    label: format!("frog-lily step {}", i + 1),
                    parent: states[i].clone(),
                    fold,
                    child,
                })
            }
            _ => None,
        })
        .collect()
}
