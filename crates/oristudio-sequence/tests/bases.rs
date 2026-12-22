//! Known bases (spec 6.3): each stored sequence is written here, replayed
//! by the engine, and recognised under all sixteen variants.
//!
//! `REGENERATE_BASES=1 cargo test -p oristudio-sequence --test bases`
//! writes the data files in `src/bases/` from the authoring below; without
//! it, the test fails when a file differs from what the authoring gives.

use oristudio_fold::{
    AnchoredFold, CollapseCrease, CollapseNamed, CollapseTo, Collapsing, CompletionLimits,
    Direction, Extent, FoldLine, PetalFold, PetalHinge, RabbitEar, Seed, Sheet, StartSide, State,
    VertexChoices, WitnessOrder,
};
use oristudio_sequence::bases::{self, KnownBases};
use oristudio_sequence::equality::{Mode, same_form};
use oristudio_sequence::plan::KnownBase;
use oristudio_sequence::plan_op::{EngineOp, PlanOp, PlanSequence};
use oristudio_sequence::symmetry::{Symmetry, Variant, transformed};
use serde_json::Value;

mod support;

type Point = [f64; 2];

const SQRT2: f64 = std::f64::consts::SQRT_2;

/// A sequence written forwards on the engine, one request at a time, each
/// named by the sheet on the state it folds.
struct Author {
    states: Vec<State>,
    ops: Vec<PlanOp>,
}

impl Author {
    fn new() -> Author {
        Author {
            states: vec![
                State::flat(Sheet::square(), StartSide::Front).unwrap_or_else(|e| panic!("{e}")),
            ],
            ops: Vec::new(),
        }
    }

    fn last(&self) -> &State {
        self.states.last().unwrap_or_else(|| panic!("no state"))
    }

    fn push(&mut self, engine: EngineOp) {
        let op = PlanOp::name(self.last(), &engine).unwrap_or_else(|e| panic!("naming: {e}"));
        let next = op
            .apply(self.last())
            .unwrap_or_else(|e| panic!("step {}: {e}", self.ops.len() + 1));
        self.ops.push(op);
        self.states.push(next);
    }

    fn line(
        &self,
        a: Point,
        b: Point,
        toward: Point,
        direction: Direction,
        seed: Seed,
    ) -> oristudio_fold::PlainFold {
        let anchored = AnchoredFold::new(FoldLine::Free { a, b }, direction)
            .toward(toward)
            .with_seed(seed);
        self.last()
            .resolve_anchored(&anchored)
            .unwrap_or_else(|e| panic!("{e}"))
            .fold
    }

    /// A valley fold of every layer on `toward`'s side of the line through
    /// the images of `a` and `b`.
    fn valley(&mut self, a: Point, b: Point, toward: Point) {
        let fold = self.line(a, b, toward, Direction::Valley, Seed::All);
        self.push(EngineOp::Fold(fold));
    }

    /// A valley precrease through every layer.
    fn precrease(&mut self, a: Point, b: Point, toward: Point) {
        let fold = self.line(a, b, toward, Direction::Valley, Seed::All);
        self.push(EngineOp::Precrease(fold, Extent::Whole));
    }

    fn turn_over(&mut self) {
        self.push(EngineOp::TurnOver);
    }

    /// The collapse that folds these creases, at the engine's first order.
    fn collapse(&mut self, creases: &[(Point, Point, CollapseTo)]) -> u64 {
        let named = CollapseNamed::existing(
            &creases
                .iter()
                .map(|&(a, b, to)| CollapseCrease {
                    a,
                    b,
                    to,
                    angle: None,
                })
                .collect::<Vec<_>>(),
        );
        let collapsing = Collapsing::new(self.last(), &named).unwrap_or_else(|e| panic!("{e}"));
        let pattern = collapsing.flat().unwrap_or_else(|| panic!("in 3D"));
        let completions = pattern
            .complete(&CompletionLimits::default())
            .unwrap_or_else(|e| panic!("{e}"));
        let (picks, _) = completions.picks(1);
        let order = completions
            .order(&picks[0])
            .unwrap_or_else(|| panic!("no order"));
        let state = pattern.state(order).unwrap_or_else(|e| panic!("{e}"));
        self.push(EngineOp::Collapse {
            named,
            held_at: None,
            order: WitnessOrder::of_state(&state).unwrap_or_else(|| panic!("no witness")),
        });
        completions.count().orders
    }

    fn petal(&mut self, ends: [Point; 2], petal: Point) {
        let [from, to] = ends.map(|p| {
            self.last()
                .resolve_point(p)
                .unwrap_or_else(|| panic!("{p:?} is off the paper"))
        });
        self.push(EngineOp::Petal(
            PetalFold {
                hinge: PetalHinge::Points { from, to },
                petal,
                direction: Direction::Valley,
            },
            VertexChoices::default(),
        ));
    }

    /// A rabbit ear of every layer on the triangle with these sheet corners,
    /// its fourth crease along the sheet direction `emergent`.
    fn rabbit_ear(&mut self, corners: [Point; 3], emergent: [f64; 2], stayer: Point) {
        let state = self.last();
        let image = |p: Point| {
            state
                .resolve_point(p)
                .unwrap_or_else(|| panic!("{p:?} is off the paper"))
        };
        let root = state
            .isometry(state.root())
            .unwrap_or_else(|| panic!("no root"));
        let [o, e] = [[0.0, 0.0], emergent].map(|v| root.apply(v));
        let op = RabbitEar {
            corners: corners.map(image),
            emergent: [e[0] - o[0], e[1] - o[1]],
            layers: Seed::All,
            stayer,
            direction: Direction::Valley,
        };
        self.push(EngineOp::RabbitEar(op, VertexChoices::default()));
    }

    /// The paper corner whose quarter of the sheet the viewer sees on top:
    /// a preliminary base's front flap, the flat diagonal down its middle.
    fn top_quarter(&self) -> Point {
        let state = self.last();
        let flipped = state.view().flipped;
        [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]
            .into_iter()
            .find(|&k: &Point| {
                let (dx, dy) = (k[0] - 0.5, k[1] - 0.5);
                let inside = [0.5 + 0.6 * dx - 0.1 * dy, 0.5 + 0.6 * dy + 0.1 * dx];
                let (Some(face), Some(image)) = (state.face_at(inside), state.image_of(inside))
                else {
                    return false;
                };
                let stack = state.stack_at(image).unwrap_or_default();
                let top = if flipped { stack.last() } else { stack.first() };
                top == Some(&face)
            })
            .unwrap_or_else(|| panic!("no quarter on top"))
    }

    /// Petal fold the preliminary base's front flap, its hinge between the
    /// points where the kite creases from the open corner meet the flap's
    /// folded edges.
    fn petal_front_flap(&mut self) {
        let corner = self.top_quarter();
        let turns = match corner {
            [1.0, 0.0] => 0,
            [1.0, 1.0] => 1,
            [0.0, 1.0] => 2,
            _ => 3,
        };
        let turn = Symmetry {
            quarter_turns: turns,
            mirrored: false,
        };
        let k = 0.5 * (SQRT2 - 1.0);
        self.petal(
            [turn.point([0.5, k]), turn.point([1.0 - k, 0.5])],
            turn.point([0.85, 0.1]),
        );
    }

    fn sequence(&self) -> PlanSequence {
        PlanSequence {
            start: StartSide::Front,
            ops: self.ops.clone(),
        }
    }
}

fn preliminary(author: &mut Author) -> u64 {
    author.precrease([0.0, 0.5], [1.0, 0.5], [0.5, 0.0]);
    author.precrease([0.5, 0.0], [0.5, 1.0], [0.0, 0.5]);
    author.turn_over();
    author.precrease([0.0, 0.0], [1.0, 1.0], [1.0, 0.0]);
    author.precrease([1.0, 0.0], [0.0, 1.0], [0.0, 0.0]);
    author.turn_over();
    author.collapse(&[
        ([0.0, 0.0], [1.0, 1.0], CollapseTo::Mountain),
        ([0.0, 0.5], [1.0, 0.5], CollapseTo::Valley),
        ([0.5, 0.0], [0.5, 1.0], CollapseTo::Valley),
    ])
}

/// The traditional sequence of each base, as the engine folds it.
fn authored(base: KnownBase) -> PlanSequence {
    let mut a = Author::new();
    let k = SQRT2 - 1.0;
    match base {
        KnownBase::Kite => {
            a.precrease([0.0, 0.0], [1.0, 1.0], [1.0, 0.0]);
            a.valley([0.0, 0.0], [1.0, k], [1.0, 0.0]);
            a.valley([0.0, 0.0], [k, 1.0], [0.0, 1.0]);
        }
        KnownBase::Blintz => {
            a.precrease([0.0, 0.0], [1.0, 1.0], [1.0, 0.0]);
            a.precrease([1.0, 0.0], [0.0, 1.0], [0.0, 0.0]);
            a.valley([0.5, 0.0], [0.0, 0.5], [0.0, 0.0]);
            a.valley([1.0, 0.5], [0.5, 0.0], [1.0, 0.0]);
            a.valley([0.5, 1.0], [1.0, 0.5], [1.0, 1.0]);
            a.valley([0.0, 0.5], [0.5, 1.0], [0.0, 1.0]);
        }
        KnownBase::Preliminary => {
            let orders = preliminary(&mut a);
            eprintln!("preliminary: the collapse has {orders} order(s); the first is stored");
        }
        KnownBase::Waterbomb => {
            a.precrease([0.0, 0.5], [1.0, 0.5], [0.5, 0.0]);
            a.precrease([0.5, 0.0], [0.5, 1.0], [0.0, 0.5]);
            a.turn_over();
            a.precrease([0.0, 0.0], [1.0, 1.0], [1.0, 0.0]);
            a.precrease([1.0, 0.0], [0.0, 1.0], [0.0, 0.0]);
            a.turn_over();
            let orders = a.collapse(&[
                ([0.0, 0.0], [1.0, 1.0], CollapseTo::Mountain),
                ([1.0, 0.0], [0.0, 1.0], CollapseTo::Mountain),
                ([0.0, 0.5], [1.0, 0.5], CollapseTo::Valley),
            ]);
            eprintln!("waterbomb: the collapse has {orders} order(s); the first is stored");
        }
        KnownBase::Fish => {
            a.precrease([0.0, 0.0], [1.0, 1.0], [1.0, 0.0]);
            a.precrease([0.0, 0.0], [1.0, k], [1.0, 0.0]);
            a.precrease([0.0, 0.0], [k, 1.0], [0.0, 1.0]);
            a.precrease([1.0, 1.0], [0.0, 1.0 - k], [0.0, 1.0]);
            a.precrease([1.0, 1.0], [1.0 - k, 0.0], [1.0, 0.0]);
            a.rabbit_ear(
                [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]],
                [0.0, -1.0],
                [0.1, 0.8],
            );
            a.rabbit_ear(
                [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0]],
                [-1.0, 0.0],
                [0.8, 0.1],
            );
        }
        KnownBase::Bird => {
            preliminary(&mut a);
            a.petal_front_flap();
            a.turn_over();
            a.petal_front_flap();
        }
        KnownBase::Frog => {
            let osf = frog_lily_osf();
            let steps = support::osf::steps(&osf);
            let (ops, _) = support::osf::plan_ops(a.last(), &steps[..29]);
            return PlanSequence {
                start: StartSide::Front,
                ops,
            };
        }
    }
    a.sequence()
}

fn frog_lily_osf() -> Value {
    let path = support::repo_root().join("tests/fixtures/cp-instructions/frog-lily.osf");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("frog-lily.osf: {e}"))
}

#[test]
fn each_stored_base_is_its_authoring() {
    let regenerate = std::env::var_os("REGENERATE_BASES").is_some();
    for base in bases::ALL {
        let authored = authored(base);
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src/bases")
            .join(bases::file_name(base));
        if regenerate {
            let text = serde_json::to_string_pretty(&authored).unwrap_or_else(|e| panic!("{e}"));
            std::fs::write(&path, text + "\n").unwrap_or_else(|e| panic!("{e}"));
            continue;
        }
        let stored = bases::sequence(base).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            stored,
            authored,
            "{} differs from its authoring: rerun with REGENERATE_BASES=1",
            path.display()
        );
    }
}

fn base_state(base: KnownBase) -> State {
    bases::sequence(base)
        .unwrap_or_else(|e| panic!("{e}"))
        .replay(Sheet::square())
        .unwrap_or_else(|e| panic!("{base:?}: {e}"))
        .pop()
        .unwrap_or_else(|| panic!("no state"))
}

#[test]
fn every_base_under_every_variant_replays_onto_its_moved_form() {
    for base in bases::ALL {
        let stored = bases::sequence(base).unwrap_or_else(|e| panic!("{e}"));
        let state = base_state(base);
        let counts = state.crease_counts();
        let mut distinct: Vec<State> = Vec::new();
        for v in Variant::all() {
            let target = transformed(&state, v).unwrap_or_else(|e| panic!("{e}"));
            let replayed = stored
                .transformed(v)
                .replay(Sheet::square())
                .unwrap_or_else(|e| panic!("{base:?} {v:?}: {e}"))
                .pop()
                .unwrap_or_else(|| panic!("no state"));
            same_form(&replayed, &target, Mode::Replay { allowed: &[] })
                .unwrap_or_else(|d| panic!("{base:?} {v:?}: {d}"));
            if !distinct
                .iter()
                .any(|s| same_form(s, &target, Mode::Search).is_ok())
            {
                distinct.push(target);
            }
        }
        eprintln!(
            "{base:?}: {} operations, {} faces, {} M {} V {} flat edges; 16 of 16 variants replay exactly onto the moved form; {} distinct forms",
            stored.ops.len(),
            state.faces().len(),
            counts.mountain,
            counts.valley,
            counts.flat,
            distinct.len()
        );
    }
}

#[test]
fn the_matcher_finds_every_base_under_every_variant() {
    let known = KnownBases::load().unwrap_or_else(|e| panic!("{e}"));
    for base in bases::ALL {
        let state = base_state(base);
        for v in Variant::all() {
            let target = transformed(&state, v).unwrap_or_else(|e| panic!("{e}"));
            let found = known
                .find(&target)
                .unwrap_or_else(|| panic!("{base:?} {v:?} not found"));
            assert_eq!(found.base, base, "{v:?}");
            let turned = known
                .find(&target.turn_over())
                .unwrap_or_else(|| panic!("{base:?} {v:?} turned over not found"));
            assert_eq!(turned.base, base, "{v:?} turned over");
            let replayed = found
                .sequence
                .replay(Sheet::square())
                .unwrap_or_else(|e| panic!("{e}"))
                .pop()
                .unwrap_or_else(|| panic!("no state"));
            same_form(&replayed, &target, Mode::Search)
                .unwrap_or_else(|d| panic!("{base:?} {v:?} as {:?}: {d}", found.variant));
        }
    }
}

#[test]
fn the_frog_lily_reaches_the_preliminary_and_frog_bases_by_its_own_route() {
    let known = KnownBases::load().unwrap_or_else(|e| panic!("{e}"));
    let osf = frog_lily_osf();
    let blank = State::flat(Sheet::square(), StartSide::Front).unwrap_or_else(|e| panic!("{e}"));
    let (ops, _) = support::osf::plan_ops(&blank, support::osf::steps(&osf));
    let replayed = PlanSequence {
        start: StartSide::Front,
        ops,
    }
    .replay(Sheet::square())
    .unwrap_or_else(|e| panic!("{e}"));
    let found = |i: usize| known.find(&replayed[i]).map(|m| (m.base, m.variant));
    let preliminary = found(5).unwrap_or_else(|| panic!("step 5 is no known base"));
    eprintln!("frog-lily step 5 (diagonal folds and squashes) is {preliminary:?}");
    assert_eq!(preliminary.0, KnownBase::Preliminary);
    let frog = found(29).unwrap_or_else(|| panic!("step 29 is no known base"));
    eprintln!("frog-lily step 29 is {frog:?}");
    assert_eq!(frog.0, KnownBase::Frog);
    let others: Vec<usize> = (1..replayed.len())
        .filter(|&i| i != 5 && i != 29 && i != 4)
        .filter(|&i| found(i).is_some())
        .collect();
    eprintln!("other frog-lily steps matched as bases: {others:?}");
    assert!(found(30).is_none() && found(54).is_none());
}
