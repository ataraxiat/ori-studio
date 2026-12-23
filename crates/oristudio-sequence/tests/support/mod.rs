#![allow(dead_code)]

pub mod osf;

use std::cell::Cell;
use std::path::{Path, PathBuf};

use oristudio_fold::{Direction, PlainFold, Sheet, SheetShape, Side, StartSide, State};
use oristudio_geometry::Line;
use oristudio_sequence::corpus::CORPUS_VARIABLE;
use oristudio_sequence::corpus_fs::Corpus;
use oristudio_sequence::sequencer::Clock;

pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Flat-Folder's `examples`, or `None` with a printed message.
pub fn corpus_dir() -> Option<PathBuf> {
    match std::env::var_os(CORPUS_VARIABLE) {
        Some(dir) => Some(PathBuf::from(dir)),
        None => {
            eprintln!("skipped: {CORPUS_VARIABLE} is unset");
            None
        }
    }
}

pub fn corpus() -> Corpus {
    Corpus::new(
        std::env::var_os(CORPUS_VARIABLE).map(PathBuf::from),
        repo_root(),
    )
}

pub fn kabuto_fixture() -> String {
    let path = repo_root().join("tests/fixtures/flat-folder/kabuto.fold");
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// A unit square with the given creases, each `(from, to, letter)`, and its
/// border split where they meet it.
pub fn square_with(creases: &[([f64; 2], [f64; 2], &str)]) -> String {
    let mut border: Vec<[f64; 2]> = vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    for &(a, b, _) in creases {
        for p in [a, b] {
            if !border.contains(&p) {
                border.push(p);
            }
        }
    }
    let around = |p: &[f64; 2]| {
        let [x, y] = *p;
        if y == 0.0 {
            x
        } else if x == 1.0 {
            1.0 + y
        } else if y == 1.0 {
            3.0 - x
        } else {
            4.0 - y
        }
    };
    border.sort_by(|p, q| around(p).total_cmp(&around(q)));
    let index = |p: [f64; 2]| border.iter().position(|q| *q == p).unwrap_or(0);
    let mut edges: Vec<[usize; 2]> = (0..border.len())
        .map(|i| [i, (i + 1) % border.len()])
        .collect();
    let mut letters: Vec<&str> = vec!["B"; edges.len()];
    for &(a, b, letter) in creases {
        edges.push([index(a), index(b)]);
        letters.push(letter);
    }
    serde_json::json!({
        "vertices_coords": border,
        "edges_vertices": edges,
        "edges_assignment": letters,
    })
    .to_string()
}

/// A clock that moves 1 ms each time it is read.
pub struct StepClock(Cell<f64>);

impl StepClock {
    pub fn new() -> StepClock {
        StepClock(Cell::new(0.0))
    }
}

impl Clock for StepClock {
    fn now_ms(&self) -> f64 {
        let now = self.0.get();
        self.0.set(now + 1.0);
        now
    }
}

/// An operation of `oristudio-fold`'s classic sequences
/// (`crates/oristudio-fold/tests/fixtures/classics/*.json`).
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "snake_case", tag = "op")]
pub enum ClassicOp {
    Fold { fold: PlainFold },
    Precrease { fold: PlainFold },
    TurnOver,
}

#[derive(serde::Deserialize)]
struct ClassicFixture {
    name: String,
    sheet: SheetShape,
    start: StartSide,
    steps: Vec<(ClassicOp, serde_json::Value)>,
}

/// A classic sequence replayed: its states, the flat sheet first, and the
/// operation that leads from each to the next.
pub struct Classic {
    pub name: String,
    pub path: Vec<State>,
    pub ops: Vec<ClassicOp>,
}

pub fn classics() -> Vec<Classic> {
    let dir = repo_root().join("crates/oristudio-fold/tests/fixtures/classics");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    let classics: Vec<Classic> = files
        .iter()
        .map(|file| {
            let text = std::fs::read_to_string(file).unwrap_or_default();
            let fixture: ClassicFixture =
                serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
            let sheet = Sheet::new(&fixture.sheet).unwrap_or_else(|e| panic!("{e}"));
            let mut path =
                vec![State::flat(sheet, fixture.start).unwrap_or_else(|e| panic!("{e}"))];
            let mut ops = Vec::new();
            for (op, _) in fixture.steps {
                let state = &path[path.len() - 1];
                let next = match &op {
                    ClassicOp::Fold { fold } => state.fold(fold).map(|f| f.state),
                    ClassicOp::Precrease { fold } => state.precrease(fold).map(|f| f.state),
                    ClassicOp::TurnOver => Ok(state.turn_over()),
                }
                .unwrap_or_else(|e| panic!("{}: {e}", fixture.name));
                path.push(next);
                ops.push(op);
            }
            Classic {
                name: fixture.name,
                path,
                ops,
            }
        })
        .collect();
    assert_eq!(classics.len(), 4, "the four classic sequences");
    classics
}

pub fn square() -> State {
    State::flat(Sheet::square(), StartSide::Front).unwrap_or_else(|e| panic!("{e}"))
}

/// `state` folded along `line` (model frame), every layer on `side`.
pub fn fold(state: &State, line: Line, side: Side, direction: Direction) -> State {
    state
        .fold(&PlainFold::new(line, side, direction))
        .unwrap_or_else(|e| panic!("{e}"))
        .state
}

pub fn line(n: [f64; 2], d: f64) -> Line {
    Line::new(n, d).unwrap_or_else(|| panic!("no line"))
}

/// One plain fold that landed: the state it folded, the fold, and the state
/// it landed.
pub struct PlainStep {
    pub label: String,
    pub parent: State,
    pub fold: PlainFold,
    pub child: State,
}

/// Every plain fold (not a precrease or a view change) of the classic
/// sequences, then of `random` seeded random sequences of `oristudio_fold::random`.
pub fn plain_steps(random: u64) -> Vec<PlainStep> {
    use oristudio_fold::random::{Op, Outcome, Sequence};
    let mut steps = Vec::new();
    for classic in classics() {
        for (i, op) in classic.ops.iter().enumerate() {
            if let ClassicOp::Fold { fold } = op {
                steps.push(PlainStep {
                    label: format!("{} step {}", classic.name, i + 1),
                    parent: classic.path[i].clone(),
                    fold: fold.clone(),
                    child: classic.path[i + 1].clone(),
                });
            }
        }
    }
    for seed in 0..random {
        let sequence = Sequence::new(seed, 8, 60).unwrap_or_else(|e| panic!("{e}"));
        for (i, step) in sequence.enumerate() {
            if let (Op::Fold(fold), Outcome::Landed(folded)) = (&step.op, &step.outcome) {
                steps.push(PlainStep {
                    label: format!("random {seed} step {i}"),
                    parent: step.parent.clone(),
                    fold: fold.clone(),
                    child: folded.state.clone(),
                });
            }
        }
    }
    steps
}

/// An operation of the kind a step of `kind` carries, for plan documents
/// that are read and written but never replayed.
pub fn op_for(kind: &oristudio_sequence::plan::StepKind) -> oristudio_sequence::plan_op::PlanOp {
    use oristudio_fold::{CollapseNamed, ReverseKind, Seed, WitnessOrder};
    use oristudio_sequence::plan::{MoveFamily, StepKind};
    use oristudio_sequence::plan_op::{Facing, PetalLine, PlanOp, Through};
    let facing = Facing {
        at: [0.25, 0.25],
        front: true,
    };
    let line = Through {
        a: [0.0, 0.5],
        b: [1.0, 0.5],
    };
    let fold = |direction| PlanOp::Fold {
        line,
        toward: [0.5, 0.75],
        direction,
        seed: Seed::All,
        placement: Default::default(),
        closure: Default::default(),
        facing,
    };
    match kind {
        StepKind::Precrease { .. } => PlanOp::Precrease {
            line,
            toward: [0.5, 0.75],
            direction: Direction::Valley,
            seed: Seed::All,
            extent: Default::default(),
            facing,
        },
        StepKind::Base { .. } => fold(Direction::Valley),
        StepKind::GuidedCollapse { .. } => PlanOp::Collapse {
            named: CollapseNamed::default(),
            held_at: None,
            order: WitnessOrder {
                faces: Vec::new(),
                orders: Vec::new(),
            },
        },
        StepKind::TurnOver => PlanOp::TurnOver,
        StepKind::Repeat { .. } => fold(Direction::Valley),
        StepKind::Move { family } => match family {
            MoveFamily::Valley => fold(Direction::Valley),
            MoveFamily::Mountain => fold(Direction::Mountain),
            MoveFamily::InsideReverse | MoveFamily::OutsideReverse => PlanOp::Reverse {
                line,
                tip: [0.5, 0.75],
                anchor: Seed::All,
                kind: if *family == MoveFamily::InsideReverse {
                    ReverseKind::Inside
                } else {
                    ReverseKind::Outside
                },
                openings: Vec::new(),
                order: None,
                facing,
            },
            MoveFamily::Petal => PlanOp::Petal {
                hinge: PetalLine::Ends {
                    from: [0.0, 0.5],
                    to: [1.0, 0.5],
                },
                petal: [0.5, 0.75],
                direction: Direction::Valley,
                order: None,
                facing,
            },
            MoveFamily::Squash => PlanOp::Squash {
                flap: [0.5, 0.75],
                target: None,
                direction: Direction::Valley,
                hinge: None,
                opening: None,
                order: None,
                facing,
            },
            other => panic!("no test operation for {other:?}"),
        },
    }
}

/// The locating a step of `kind` needs to be built: a precrease's, exact or
/// by eye.
pub fn locating_for(
    kind: &oristudio_sequence::plan::StepKind,
) -> Option<oristudio_sequence::plan::Locating> {
    use oristudio_sequence::creasing::{How, Part};
    use oristudio_sequence::plan::{Locating, StepKind};
    match kind {
        StepKind::Precrease { exact: true } => Some(Locating::Existing {
            part: Part::Edge {
                side: None,
                segment: [[0.0, 0.0], [1.0, 0.0]],
            },
        }),
        StepKind::Precrease { exact: false } => Some(Locating::Construction {
            how: How::ByEye,
            step: None,
        }),
        _ => None,
    }
}
