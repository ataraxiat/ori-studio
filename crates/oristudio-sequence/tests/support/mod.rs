#![allow(dead_code)]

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
