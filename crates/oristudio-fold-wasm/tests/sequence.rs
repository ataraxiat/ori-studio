//! Make instructions on the bridge, natively
//! (`implementation-plans/make-instructions.md`, sections 1 to 3 and 5):
//!
//! - a session lists kabuto's orders from the import the Layer order dialog
//!   opens on, the same forms Import CP gives;
//! - `decide_layer_order` decides the state `pick_layer_order` lands;
//! - every order the dialog reaches picks a listed form, and every line a
//!   plan precreases lies on a crease of the pattern as Edit draws it, on an
//!   asymmetric pattern as well as kabuto;
//! - a plan's Fold draft replays, through `Bridge::apply`, to every step's
//!   `after`, read back from the JSON the app gets;
//! - one corrupted op refuses the whole draft, naming its step;
//! - `sequenceCapabilities().moveSearch` is what the build's search does.
#![cfg(not(target_arch = "wasm32"))]

use std::cell::Cell;
use std::collections::BTreeSet;
use std::time::Duration;

use oristudio_cp::geometry::LineColor;
use oristudio_fold::steer::{StepBy, StepDirection};
use oristudio_fold::{KernelFrame, StartSide, State};
use oristudio_fold_wasm::bridge::Bridge;
use oristudio_fold_wasm::canonical::canonical_keys;
use oristudio_fold_wasm::io::kernel::{cp_json, load, model_of_cp_json};
use oristudio_fold_wasm::io::{CpFile, CpFormat, Imports, LayerOpening, Limits, Target};
use oristudio_fold_wasm::keys::op_from_json;
use oristudio_fold_wasm::sequence::capabilities;
use oristudio_fold_wasm::sequence::fold_draft::fold_draft;
use oristudio_fold_wasm::sequence::session::{Answer, Completed, Drafted, Session};
use oristudio_fold_wasm::steer::{
    LayerLimits, LayerSessions, LayerSolutionCaps, Opening, Stepping,
};
use oristudio_fold_wasm::wire::{Choices, Outcome, Paper};
use oristudio_sequence::digest::StateRef;
use oristudio_sequence::plan::{FinalProof, Plan, PlanStatus, StopReason};
use oristudio_sequence::sequencer::{self, Clock};
use serde_json::{Value, json};

const KABUTO: &str = "tests/fixtures/flat-folder/kabuto.fold";

/// A pattern with no symmetry of the square, five orders and `F` lines: a
/// plan in another frame than Edit's puts its creases off the pattern's.
const ASYMMETRIC: &str = "tests/fixtures/flat-folder/r069-s07.fold";

/// The sequencer's tests' limit: a state limit, and no time limit a test
/// could hit.
const LIMITS: sequencer::Limits = sequencer::Limits {
    max_states: 200,
    time_budget: Duration::from_secs(1_000_000),
};

/// A clock that moves 1 ms each time it is read.
struct StepClock(Cell<f64>);

impl StepClock {
    fn new() -> StepClock {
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

fn repo(relative: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

/// A pattern file as Edit holds and exports it: the CP kernel's reading,
/// written by its FOLD writer. The app opens a session on this text.
fn edit_text(path: &str) -> String {
    let bytes = std::fs::read(repo(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    cp_json(&load(CpFormat::Fold, &bytes).expect("the kernel reads the file")).expect("cpJson")
}

fn session_on(path: &str) -> Session {
    let text = edit_text(path);
    match Session::open(&text, &text, LIMITS) {
        Ok(session) => session,
        Err(error) => panic!("{path}: {error:?}"),
    }
}

fn session() -> Session {
    session_on(KABUTO)
}

/// Import CP of the same text, as the Fold workspace makes it: the
/// import Edit's pattern lands as.
fn import_cp(path: &str) -> (Imports, u32) {
    let mut imports = Imports::new();
    let opened = match imports.open(
        &Bridge::new(),
        CpFile::of(CpFormat::Fold),
        edit_text(path).as_bytes(),
        Target::Empty {
            start_side: StartSide::Front,
            held: None,
        },
        &Limits::default(),
    ) {
        Ok(Outcome::Ok(opened)) => opened,
        other => panic!("{path}: {other:?}"),
    };
    (imports, opened.import)
}

fn keys(state: &State) -> BTreeSet<String> {
    canonical_keys(state).into_iter().collect()
}

/// A segment's ends, in either order, to a millionth.
fn segment_key(a: [f64; 2], b: [f64; 2]) -> String {
    let point = |p: [f64; 2]| format!("{:.6},{:.6}", p[0] + 0.0, p[1] + 0.0);
    let (a, b) = (point(a), point(b));
    if a <= b {
        format!("{a};{b}")
    } else {
        format!("{b};{a}")
    }
}

/// A canonical mark key's segment (`m:x,y;x,y:L`, in billionths), as
/// [`segment_key`] spells it.
fn mark_segment(key: &str) -> String {
    let ends: Vec<[f64; 2]> = key
        .trim_start_matches("m:")
        .split(':')
        .next()
        .expect("ends")
        .split(';')
        .map(|point| {
            let mut xy = point
                .split(',')
                .map(|n| n.parse::<f64>().expect("a number") / 1e9);
            [xy.next().expect("x"), xy.next().expect("y")]
        })
        .collect();
    segment_key(ends[0], ends[1])
}

fn generous() -> LayerLimits {
    LayerLimits::default()
}

/// Every layer order the dialog's stepper reaches from the one `opening`
/// shows: its relations, each once (as `tests/import_layer_order.rs`).
fn every_dialog_order(opening: &LayerOpening) -> Vec<Vec<u32>> {
    let mut layers = LayerSessions::new();
    let shown: Vec<u32> = oristudio_fold::steer::scene_relations(&opening.shown)
        .iter()
        .flat_map(|r| [r.upper_face as u32, r.lower_face as u32])
        .collect();
    let session = match layers.open_showing(&opening.source, &shown, &generous()) {
        Ok(Opening::Opened(opened)) => opened.session,
        other => panic!("{other:?}"),
    };
    let cursor = layers
        .solutions_start(session, &LayerSolutionCaps::default())
        .expect("cursor");
    while !layers
        .solutions_advance(session, cursor, &generous())
        .expect("count")
        .done
    {}
    let mut orders = vec![layers.oriedita_relations(session).expect("relations")];
    for direction in [StepDirection::Previous, StepDirection::Next] {
        loop {
            match layers
                .step(session, cursor, StepBy::LayerOrder, direction, &generous())
                .expect("step")
            {
                Stepping::Moved(_) => {
                    let relations = layers.oriedita_relations(session).expect("relations");
                    if !orders.contains(&relations) {
                        orders.push(relations);
                    }
                }
                Stepping::End => break,
                Stepping::TimedOut(out) => panic!("a step timed out: {out:?}"),
            }
        }
    }
    orders
}

/// The listed order `listed` searched to its end and completed.
fn completed(session: &mut Session, listed: usize, clock: &StepClock) -> Completed {
    match session.pick_listed(listed, clock).expect("a listed order") {
        Answer::Ok(_) => {}
        Answer::Refused { refusal } => panic!("{refusal:?}"),
    }
    while session
        .search(5.0, clock)
        .expect("searching")
        .done
        .is_none()
    {}
    session.complete(clock).expect("a picked form")
}

/// The draft the app gets, read from its JSON, replayed on a fresh bridge:
/// each step's state, or the first that is refused.
fn replay_json(value: &Value) -> Vec<StateRef> {
    let draft = &value["foldDraft"];
    let paper: Paper = serde_json::from_value(draft["paper"].clone()).expect("a FoldPaper");
    let mut bridge = Bridge::new();
    let Outcome::Ok(sheet) = bridge.sheet(&paper) else {
        panic!("the paper is refused")
    };
    let mut at = sheet.state;
    let mut landed = Vec::new();
    for step in draft["steps"].as_array().expect("steps") {
        let op = op_from_json(step["op"].clone()).unwrap_or_else(|e| panic!("{e}: {step}"));
        let choices: Choices =
            serde_json::from_value(step.get("choices").cloned().unwrap_or(json!({})))
                .expect("choices");
        at = match bridge.apply(at, &op, &choices) {
            Ok(Outcome::Ok(applied)) => applied.state,
            other => panic!("{other:?}: {step}"),
        };
        landed.push(StateRef::of(bridge.flat_state(at).expect("flat")));
    }
    landed
}

#[test]
fn the_session_lists_the_orders_import_cp_lands() {
    for (path, orders) in [(KABUTO, 9), (ASYMMETRIC, 5)] {
        let session = session_on(path);
        let forms = session.forms();
        assert_eq!(
            (forms.count.orders, forms.count.exact),
            (orders, true),
            "{path}"
        );
        assert_eq!(
            (forms.listed, forms.more),
            (orders as usize, false),
            "{path}"
        );
        let (imports, import) = import_cp(path);
        let (pattern, completions) = imports.completed(import).expect("held");
        for listed in 0..forms.listed {
            let form = session.form(listed).expect("a listed form");
            let order = completions.order(&form.choice).expect("Import CP's order");
            let expected = keys(&pattern.state(order).expect("Import CP's state"));
            // Import CP marks an `F` line on the paper; the sequencer folds
            // without it and keeps it as the form's flat lines.
            let (marks, rest): (BTreeSet<String>, BTreeSet<String>) =
                expected.into_iter().partition(|key| key.starts_with("m:"));
            assert_eq!(keys(&form.state), rest, "{path} order {listed}");
            let flat: BTreeSet<String> = form
                .flat_lines
                .iter()
                .map(|line| segment_key(line.a, line.b))
                .collect();
            let marked: BTreeSet<String> = marks.iter().map(|key| mark_segment(key)).collect();
            assert_eq!(
                flat, marked,
                "{path} order {listed}: the flat lines are Import CP's marks"
            );
        }
    }
    let session = session();
    let forms = session.forms();
    let pictures = session.form_pictures(0).expect("pictures");
    assert!(pictures.front.starts_with("<svg") && pictures.back.starts_with("<svg"));
    assert_ne!(pictures.front, pictures.back);
    assert!(session.form_pictures(forms.listed).is_err());
}

#[test]
fn decide_layer_order_is_the_state_pick_layer_order_lands() {
    let bytes = std::fs::read(repo(KABUTO)).expect("kabuto");
    let mut bridge = Bridge::new();
    let mut imports = Imports::new();
    let opened = match imports.open(
        &bridge,
        CpFile::of(CpFormat::Fold),
        &bytes,
        Target::Empty {
            start_side: StartSide::Front,
            held: None,
        },
        &Limits::default(),
    ) {
        Ok(Outcome::Ok(opened)) => opened,
        other => panic!("{other:?}"),
    };
    let choice = vec![0; opened.components.len()];
    let opening = match imports.layer_opening(opened.import, &choice) {
        Ok(Outcome::Ok(opening)) => opening,
        other => panic!("{other:?}"),
    };
    let orders = every_dialog_order(&opening);
    assert_eq!(orders.len(), 9, "the dialog reaches every order");
    for relations in &orders {
        let digest = &opening.source.digest;
        let decided = match imports.decide_layer_order(opened.import, digest, relations, None) {
            Ok(Outcome::Ok(state)) => state,
            other => panic!("{other:?}"),
        };
        let landed =
            match imports.pick_layer_order(&mut bridge, opened.import, digest, relations, None) {
                Ok(Outcome::Ok(landed)) => landed,
                other => panic!("{other:?}"),
            };
        let state = bridge.flat_state(landed.state).expect("flat");
        assert_eq!(keys(&decided), keys(state));
    }
    // A refusal and a mistake are the pick's own.
    let clash: Vec<u32> = orders[0]
        .chunks_exact(2)
        .flat_map(|p| [p[1], p[0]])
        .collect();
    let digest = &opening.source.digest;
    assert!(matches!(
        imports.decide_layer_order(opened.import, digest, &clash, None),
        Ok(Outcome::Refused(_))
    ));
    assert!(matches!(
        imports.pick_layer_order(&mut bridge, opened.import, digest, &clash, None),
        Ok(Outcome::Refused(_))
    ));
    assert!(
        imports
            .decide_layer_order(opened.import, "not-the-digest", &orders[0], None)
            .is_err()
    );
}

#[test]
fn every_order_the_dialog_reaches_picks_a_listed_form() {
    for path in [KABUTO, ASYMMETRIC] {
        let mut session = session_on(path);
        let clock = StepClock::new();
        let opening = match session.layer_opening().expect("an opening") {
            Answer::Ok(opening) => opening,
            Answer::Refused { refusal } => panic!("{path}: {refusal:?}"),
        };
        let mut picked = BTreeSet::new();
        for relations in every_dialog_order(&opening) {
            match session
                .pick_from_dialog(&opening.source.digest, &relations, &clock)
                .expect("the dialog's own relations")
            {
                Answer::Ok(pick) => picked.insert(pick.choice),
                Answer::Refused { refusal } => panic!("{path}: {refusal:?}"),
            };
        }
        let listed: BTreeSet<Vec<usize>> = (0..session.forms().listed)
            .map(|i| session.form(i).expect("form").choice)
            .collect();
        assert_eq!(picked, listed, "{path}");
    }
    let mut session = session();
    let clock = StepClock::new();
    let picked_json = serde_json::to_value(session.pick_listed(0, &clock).expect("a listed order"))
        .expect("json");
    assert_eq!(picked_json["status"], "ok");
    assert!(picked_json["choice"].is_array());
}

/// Every line a plan's creasing steps make for the pattern lies on a crease
/// of the pattern as Edit draws it: the step's sheet segment, taken to Edit's
/// model space as Send to Edit takes a sheet (`KernelFrame`), runs along an
/// M or V line of the kernel's reading of the text the session opened on,
/// and overlaps it. On a pattern with no symmetry, a plan in a mirrored or
/// turned frame puts its lines where Edit has none.
#[test]
fn every_line_a_plan_precreases_lies_on_a_crease_edit_draws() {
    let clock = StepClock::new();
    for path in [ASYMMETRIC, KABUTO] {
        let text = edit_text(path);
        let edit: Vec<[[f64; 2]; 2]> = model_of_cp_json(&text)
            .expect("the kernel reads its own text")
            .line_segments
            .iter()
            .filter(|s| matches!(s.color, LineColor::Red1 | LineColor::Blue2))
            .map(|s| [[s.a.x, s.a.y], [s.b.x, s.b.y]])
            .collect();
        let mut session = session_on(path);
        let mut checked = 0;
        for listed in 0..session.forms().listed.min(2) {
            let sheet = session.form(listed).expect("form").state.sheet().clone();
            let frame = KernelFrame::of(&sheet);
            let plan = serde_json::to_value(completed(&mut session, listed, &clock).plan)
                .expect("plan json");
            for step in plan["creasing"]["steps"].as_array().into_iter().flatten() {
                if step["role"] != "target" {
                    continue;
                }
                let end = |i: usize| -> [f64; 2] {
                    let at: [f64; 2] =
                        serde_json::from_value(step["segment"][i].clone()).expect("a point");
                    frame.to_model(at)
                };
                let (a, b) = (end(0), end(1));
                assert!(
                    edit.iter().any(|crease| lies_along([a, b], *crease)),
                    "{path} order {listed}: creasing step {} at {a:?}..{b:?} is on no crease of Edit's",
                    step["id"]
                );
                checked += 1;
            }
        }
        assert!(
            checked > 0,
            "{path}: no plan precreases a line of the pattern"
        );
    }
}

/// `crease` lies on the line through `segment` and overlaps it, in model
/// units.
fn lies_along(segment: [[f64; 2]; 2], crease: [[f64; 2]; 2]) -> bool {
    const TOL: f64 = 1e-3;
    let [a, b] = segment;
    let along = [b[0] - a[0], b[1] - a[1]];
    let length = along[0].hypot(along[1]);
    let off = |p: [f64; 2]| ((p[0] - a[0]) * along[1] - (p[1] - a[1]) * along[0]).abs() / length;
    let at = |p: [f64; 2]| ((p[0] - a[0]) * along[0] + (p[1] - a[1]) * along[1]) / length;
    let (c, d) = (at(crease[0]), at(crease[1]));
    off(crease[0]) < TOL && off(crease[1]) < TOL && c.max(d) > TOL && c.min(d) < length - TOL
}

/// The designed fallback: when Edit's fold of the creases does not trace the
/// import's faces (here, Edit holds another pattern), the session says so
/// with Import CP's code, and the listed forms still pick.
#[test]
fn a_pattern_the_dialog_cannot_open_on_still_picks_from_the_list() {
    let mut session = match Session::open(&edit_text(KABUTO), &edit_text(ASYMMETRIC), LIMITS) {
        Ok(session) => session,
        Err(error) => panic!("{error:?}"),
    };
    let clock = StepClock::new();
    let refusal = match session.layer_opening().expect("an answer") {
        Answer::Refused { refusal } => refusal,
        Answer::Ok(_) => panic!("the dialog opened over another pattern"),
    };
    assert_eq!(refusal.code, "import_layer_unavailable");
    let value = serde_json::to_value(Answer::<()>::Refused { refusal }).expect("json");
    assert_eq!(value["status"], "refused");
    assert_eq!(value["refusal"]["code"], "import_layer_unavailable");
    assert!(value["refusal"]["message"].is_string());
    assert!(
        session.pick_from_dialog("no-opening", &[], &clock).is_err(),
        "relations without an opening are a mistake"
    );
    match session.pick_listed(3, &clock).expect("a listed order") {
        Answer::Ok(pick) => assert_eq!(pick.choice, session.form(3).expect("form").choice),
        Answer::Refused { refusal } => panic!("{refusal:?}"),
    }
    assert!(session.pick_listed(9, &clock).is_err(), "nine are listed");
}

#[test]
fn the_fold_draft_of_a_kabuto_plan_replays_to_every_after() {
    let mut session = session();
    let clock = StepClock::new();
    for listed in [0, 4] {
        let done = completed(&mut session, listed, &clock);
        let plan = &done.plan;
        let kinds: Vec<&str> = plan.steps.iter().map(|s| op_kind(s.op())).collect();
        eprintln!(
            "kabuto order {listed}: {} in {} steps: {kinds:?}",
            plan.status.as_str(),
            plan.steps.len()
        );
        assert_eq!(plan.summary.final_proof, FinalProof::Passed);
        let value = serde_json::to_value(&done).expect("json");
        assert_eq!(
            value["plan"],
            serde_json::to_value(plan).expect("plan json")
        );
        let Drafted::FoldDraft(draft) = &done.draft else {
            panic!("{:?}", done.draft)
        };
        assert_eq!(draft.steps.len(), plan.steps.len());
        let afters: Vec<StateRef> = plan.steps.iter().map(|s| s.after().clone()).collect();
        assert_eq!(replay_json(&value), afters, "order {listed}");
        assert!(
            value["foldDraft"]["steps"]
                .as_array()
                .expect("steps")
                .iter()
                .enumerate()
                .all(|(i, step)| step["planStep"] == i),
            "every draft step names its plan step"
        );
    }
}

#[test]
fn the_fold_draft_of_a_collapse_replays_to_its_after() {
    let session = session();
    let form = session.form(0).expect("form");
    let none = sequencer::Limits {
        max_states: 0,
        ..LIMITS
    };
    let plan = sequencer::plan(&form, &none, &StepClock::new());
    assert_eq!(plan.status, PlanStatus::CollapseOnly);
    let paper = oristudio_fold_wasm::io::AdoptedPaper::Square;
    let draft = fold_draft(&plan, &paper).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(draft.steps.len(), plan.steps.len());
    assert!(draft.steps.iter().any(|s| s.op["kind"] == "collapse"));
}

/// Each known base's own finished form plans from that base: its stored
/// steps (precreases, folds, turn-overs, squashes, petal and rabbit-ear
/// folds, a collapse) drafted and replayed.
#[test]
fn the_fold_draft_of_every_known_base_replays_to_every_after() {
    let sheet = oristudio_fold::Sheet::new(&oristudio_fold::SheetShape::Square).expect("square");
    for base in oristudio_sequence::bases::ALL {
        let stored = oristudio_sequence::bases::sequence(base).unwrap_or_else(|e| panic!("{e}"));
        let states = stored
            .replay(sheet.clone())
            .unwrap_or_else(|e| panic!("{e}"));
        let form = oristudio_sequence::forms::FinishedForm {
            index: None,
            choice: Vec::new(),
            state: states.last().expect("a state").clone(),
            input_hash: String::new(),
            flat_lines: Vec::new(),
        };
        let plan = sequencer::plan(&form, &LIMITS, &StepClock::new());
        let kinds: BTreeSet<&str> = plan.steps.iter().map(|s| op_kind(s.op())).collect();
        eprintln!(
            "{base:?}: {} in {} steps: {kinds:?}",
            plan.status.as_str(),
            plan.steps.len()
        );
        assert_eq!(plan.summary.final_proof, FinalProof::Passed, "{base:?}");
        let draft = fold_draft(&plan, &oristudio_fold_wasm::io::AdoptedPaper::Square)
            .unwrap_or_else(|e| panic!("{base:?}: {e}"));
        assert_eq!(draft.steps.len(), plan.steps.len(), "{base:?}");
    }
}

/// The last state of a Fold example's first sequence, replayed.
#[cfg(feature = "move-search")]
fn example_state(name: &str) -> State {
    let path = repo(&format!("tests/fixtures/fold-examples/{name}.osf"));
    let doc: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("example")).expect("json");
    let sequence = &doc["workspace"]["foldSequences"][0];
    let paper: Paper = serde_json::from_value(sequence["paper"].clone()).expect("paper");
    let mut bridge = Bridge::new();
    let Outcome::Ok(sheet) = bridge.sheet(&paper) else {
        panic!("{name}: the paper is refused")
    };
    let mut at = sheet.state;
    for step in sequence["steps"].as_array().expect("steps") {
        let op = op_from_json(step["op"].clone()).unwrap_or_else(|e| panic!("{name}: {e}"));
        let choices: Choices =
            serde_json::from_value(step.get("choices").cloned().unwrap_or(json!({})))
                .expect("choices");
        at = match bridge.apply(at, &op, &choices) {
            Ok(Outcome::Ok(applied)) => applied.state,
            other => panic!("{name}: {other:?}"),
        };
    }
    bridge.flat_state(at).expect("flat").clone()
}

/// A reverse fold the search finds, drafted as the document's own
/// `inside-reverse` or `outside-reverse` step.
#[cfg(feature = "move-search")]
#[test]
fn the_fold_draft_of_a_reverse_fold_replays_to_every_after() {
    for name in ["kite-outside-reverse", "inside-reverse-nested-pairs"] {
        let form = oristudio_sequence::forms::FinishedForm {
            index: None,
            choice: Vec::new(),
            state: example_state(name),
            input_hash: String::new(),
            flat_lines: Vec::new(),
        };
        let plan = sequencer::plan(&form, &LIMITS, &StepClock::new());
        let kinds: Vec<&str> = plan.steps.iter().map(|s| op_kind(s.op())).collect();
        eprintln!(
            "{name}: {} in {} steps: {kinds:?}",
            plan.status.as_str(),
            plan.steps.len()
        );
        let draft = fold_draft(&plan, &oristudio_fold_wasm::io::AdoptedPaper::Square)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(draft.steps.len(), plan.steps.len(), "{name}");
        let reverse = draft
            .steps
            .iter()
            .filter(|s| s.op["kind"] == "inside-reverse" || s.op["kind"] == "outside-reverse")
            .count();
        assert!(reverse > 0, "{name}: the plan folds a reverse");
    }
}

#[test]
fn a_corrupted_op_refuses_the_whole_draft_with_its_step() {
    let mut session = session();
    let clock = StepClock::new();
    let plan = completed(&mut session, 0, &clock).plan;
    let mut value = serde_json::to_value(&plan).expect("json");
    let steps = value["steps"].as_array_mut().expect("steps");
    let (index, step) = steps
        .iter_mut()
        .enumerate()
        .rev()
        .find(|(_, s)| {
            // `after` records every crease and the order, but no crease
            // mark: a partial precrease's mark is held by the next step that
            // needs it.
            s["op"]["op"] == "fold"
                || s["op"]["op"] == "collapse"
                || (s["op"]["op"] == "precrease" && s["op"]["extent"]["kind"] == "whole")
        })
        .expect("a fold, a whole precrease or a collapse");
    if step["op"]["op"] == "collapse" {
        // One stored pair the other way round.
        let sign = step["op"]["order"]["orders"][0][2]
            .as_i64()
            .expect("a sign");
        step["op"]["order"]["orders"][0][2] = json!(-sign);
    } else {
        // Moved off its line, across it: another line through `b`.
        let point = |key: &str| -> [f64; 2] {
            serde_json::from_value(step["op"]["line"][key].clone()).expect("a point")
        };
        let (a, b) = (point("a"), point("b"));
        let length = (b[0] - a[0]).hypot(b[1] - a[1]);
        let normal = [-(b[1] - a[1]) / length, (b[0] - a[0]) / length];
        step["op"]["line"]["a"] = json!([a[0] + 0.013 * normal[0], a[1] + 0.013 * normal[1]]);
    }
    let corrupted: Plan = serde_json::from_value(value).expect("still a plan");
    let refused = fold_draft(&corrupted, &oristudio_fold_wasm::io::AdoptedPaper::Square)
        .expect_err("the corrupted step lands elsewhere");
    eprintln!("refused: {refused}");
    assert_eq!(refused.step, index);
    let json = serde_json::to_value(&refused).expect("json");
    assert_eq!(json["step"], index);
    assert!(json["reason"].is_string());
}

#[test]
fn a_stopped_session_plans_from_what_its_search_found() {
    let mut session = session();
    let clock = StepClock::new();
    assert!(session.search(5.0, &clock).is_err(), "no form is picked");
    assert!(session.complete(&clock).is_err(), "no form is picked");
    match session.pick_listed(0, &clock).expect("listed") {
        Answer::Ok(_) => {}
        Answer::Refused { refusal } => panic!("{refusal:?}"),
    }
    if cfg!(feature = "move-search") {
        let progress = session.search(5.0, &clock).expect("searching");
        assert!(
            progress.states > 0 && progress.done.is_none(),
            "{progress:?}"
        );
    }
    session.stop();
    let progress = session.search(5.0, &clock).expect("stopped");
    assert_eq!(progress.done, Some(StopReason::Stopped));
    let progress_json = serde_json::to_value(&progress).expect("json");
    assert_eq!(progress_json["done"], "stopped");
    assert!(progress_json["elapsedMs"].is_number());
    let done = session.complete(&clock).expect("completed");
    assert_eq!(done.plan.summary.stop_reason, StopReason::Stopped);
    assert_eq!(done.plan.summary.final_proof, FinalProof::Passed);
}

#[test]
fn a_pattern_the_sequencer_refuses_does_not_open() {
    let refusal = match Session::open("{}", "{}", LIMITS) {
        Err(oristudio_fold_wasm::sequence::session::OpenError::Refused(refusal)) => refusal,
        Err(other) => panic!("{other:?}"),
        Ok(_) => panic!("an empty document opens"),
    };
    assert!(!refusal.code.is_empty() && !refusal.message.is_empty());
}

#[test]
fn the_capabilities_say_what_the_build_plans_with() {
    let value = serde_json::to_value(capabilities()).expect("json");
    // What the search does: a build of the workspace unifies the
    // sequencer's default features, whatever this crate's are.
    let searches = !oristudio_sequence::family::Family::ALL.is_empty();
    assert_eq!(value["moveSearch"], searches);
    if cfg!(feature = "move-search") {
        assert_eq!(value["moveSearch"], true, "the feature is forwarded");
    }
    assert_eq!(value["planVersion"], oristudio_sequence::plan::PLAN_VERSION);
    assert_eq!(value["toolVersion"], oristudio_sequence::plan::TOOL_VERSION);
    assert_eq!(value["engineVersion"], oristudio_fold::FOLD_ENGINE_VERSION);
}

fn op_kind(op: &oristudio_sequence::plan_op::PlanOp) -> &'static str {
    use oristudio_sequence::plan_op::PlanOp;
    match op {
        PlanOp::Fold { .. } => "fold",
        PlanOp::Precrease { .. } => "precrease",
        PlanOp::TurnOver => "turn_over",
        PlanOp::Rotate { .. } => "rotate",
        PlanOp::Reverse { .. } => "reverse",
        PlanOp::Crimp { .. } => "crimp",
        PlanOp::Tuck { .. } => "tuck",
        PlanOp::Sink { .. } => "sink",
        PlanOp::Squash { .. } => "squash",
        PlanOp::Petal { .. } => "petal",
        PlanOp::RabbitEar { .. } => "rabbit_ear",
        PlanOp::Collapse { .. } => "collapse",
    }
}
