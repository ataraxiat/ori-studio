//! The `frog-lily` benchmark (`docs/specs/2026-12-22-crease-pattern-instructions-design.md`,
//! section 4): the traditional frog base continued to the flat lily, folded
//! forwards with the engine's own moves in `tests/fixtures/cp-instructions/frog-lily.osf`.
//! Its crease pattern (`frog-lily.fold`), the final state's canonical keys and
//! the place of its layer order among the orders that pattern folds to
//! (`frog-lily.authored.json`) are what that replay produces;
//! `REGENERATE_FROG_LILY=1` writes them again.
#![cfg(not(target_arch = "wasm32"))]

use std::path::PathBuf;

use oristudio_fold::{
    CompletionLimits, CreaseKind, CreasePatternInput, FOLD_ENGINE_VERSION, ImportKind,
    ImportSegment, ImportSpace, ImportTarget, ImportedPattern, Letter, StartSide, State,
    WitnessOrder,
};
use oristudio_fold_wasm::bridge::Bridge;
use oristudio_fold_wasm::canonical::canonical_keys;
use oristudio_fold_wasm::wire::{Choices, Op, Outcome, Paper};
use serde_json::{Value, json};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

fn read(name: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(fixture(name)).unwrap()).unwrap()
}

fn sequence(name: &str) -> Value {
    read(name)["workspace"]["foldSequences"][0].clone()
}

/// The app's `fs1` fingerprint (`apps/web/src/lib/keyDigest.ts`,
/// `foldDigest.ts`): two FNV-1a streams over the keys sorted, each key
/// followed by `;`, read as UTF-16 code units as JavaScript reads them.
fn fs1(keys: &[String]) -> String {
    let mut keys = keys.to_vec();
    keys.sort_unstable();
    let (mut h1, mut h2) = (0x811c_9dc5_u32, 0x9dc5_811c_u32);
    for key in &keys {
        for unit in key.encode_utf16().chain([0x3b]) {
            h1 = (h1 ^ u32::from(unit)).wrapping_mul(0x0100_0193);
            h2 = (h2 ^ u32::from(unit)).wrapping_mul(0x85eb_ca6b);
        }
    }
    format!("fs1:{h1:08x}{h2:08x}")
}

/// Each step of a chained sequence folded from the one before: the bridge
/// and the handle of every landed state, in step order.
fn replay(doc: &Value) -> (Bridge, Vec<u32>) {
    let mut bridge = Bridge::new();
    let paper: Paper = serde_json::from_value(doc["paper"].clone()).unwrap();
    let Outcome::Ok(sheet) = bridge.sheet(&paper) else {
        panic!("the paper is refused");
    };
    let mut at = sheet.state;
    let mut landed = Vec::new();
    for (index, step) in doc["steps"].as_array().unwrap().iter().enumerate() {
        let parent = if index == 0 {
            Value::Null
        } else {
            doc["steps"][index - 1]["id"].clone()
        };
        assert_eq!(
            step["parent"],
            parent,
            "step {} folds the one before",
            index + 1
        );
        let op: Op = serde_json::from_value(step["op"].clone()).unwrap();
        let choices: Choices =
            serde_json::from_value(step.get("choices").cloned().unwrap_or(json!({}))).unwrap();
        at = match bridge.apply(at, &op, &choices).unwrap() {
            Outcome::Ok(applied) => applied.state,
            Outcome::Refused(refusal) => panic!(
                "step {} ({}) refused {}: {}",
                index + 1,
                step["note"],
                refusal.code(),
                serde_json::to_string(&refusal).unwrap()
            ),
        };
        landed.push(at);
    }
    (bridge, landed)
}

/// The state's crease pattern as FOLD, in the unit sheet frame (y up). A
/// crease left flat is `F`, its remembered letter in Ori Studio's
/// `oristudio:edges_fold_direction_hint` (1 mountain, 2 valley) so that
/// importing the file again gives back the same flat creases.
fn crease_pattern(state: &State) -> Value {
    assert!(
        state.crease_marks().is_empty(),
        "a crease mark has no FOLD edge"
    );
    let mut used = vec![None; state.vertices().len()];
    let mut vertices = Vec::new();
    let mut edges = Vec::new();
    let mut assignments = Vec::new();
    let mut hints = Vec::new();
    for crease in state.creases() {
        let ends = crease.vertices.map(|v| {
            let v = v.0 as usize;
            *used[v].get_or_insert_with(|| {
                vertices.push(state.vertices()[v]);
                vertices.len() - 1
            })
        });
        let (assignment, hint) = match crease.kind {
            CreaseKind::Border => ("B", 0),
            CreaseKind::Folded(Letter::Mountain) => ("M", 0),
            CreaseKind::Folded(Letter::Valley) => ("V", 0),
            CreaseKind::Flat(Letter::Mountain) => ("F", 1),
            CreaseKind::Flat(Letter::Valley) => ("F", 2),
        };
        edges.push(ends);
        assignments.push(assignment);
        hints.push(hint);
    }
    json!({
        "file_spec": 1.1,
        "file_creator": "Ori Studio",
        "file_author": "Traditional",
        "file_title": "Frog base to the flat lily",
        "file_description": "The crease pattern of the last step of frog-lily.osf, as the Fold engine folds it. The unit sheet frame, y up. F is a crease that is flat at the end; oristudio:edges_fold_direction_hint holds the letter it remembers (1 mountain, 2 valley). Regenerate with REGENERATE_FROG_LILY=1 cargo test -p oristudio-fold-wasm --test cp_instructions_frog_lily.",
        "file_classes": ["singleModel"],
        "frame_classes": ["creasePattern"],
        "frame_attributes": ["2D"],
        "vertices_coords": vertices,
        "edges_vertices": edges,
        "edges_assignment": assignments,
        "oristudio:edges_fold_direction_hint": hints,
    })
}

/// A FOLD crease pattern as Import CP takes it, in the sheet frame.
fn import_input(fold: &Value) -> CreasePatternInput {
    let coords: Vec<[f64; 2]> = serde_json::from_value(fold["vertices_coords"].clone()).unwrap();
    let edges: Vec<[usize; 2]> = serde_json::from_value(fold["edges_vertices"].clone()).unwrap();
    let assignments: Vec<String> =
        serde_json::from_value(fold["edges_assignment"].clone()).unwrap();
    let hints: Vec<u8> =
        serde_json::from_value(fold["oristudio:edges_fold_direction_hint"].clone()).unwrap();
    let segments = edges
        .iter()
        .zip(&assignments)
        .zip(&hints)
        .map(|((&[a, b], assignment), hint)| ImportSegment {
            from: coords[a],
            to: coords[b],
            kind: match (assignment.as_str(), hint) {
                ("B", 0) => ImportKind::Border,
                ("M", 0) => ImportKind::Mountain,
                ("V", 0) => ImportKind::Valley,
                ("F", 1) => ImportKind::Unassigned {
                    hint: Some(Letter::Mountain),
                },
                ("F", 2) => ImportKind::Unassigned {
                    hint: Some(Letter::Valley),
                },
                other => panic!("an edge {other:?}"),
            },
        })
        .collect();
    CreasePatternInput {
        space: ImportSpace::Sheet,
        segments,
    }
}

fn sorted_keys(state: &State) -> Vec<String> {
    let mut keys = canonical_keys(state);
    keys.sort_unstable();
    keys
}

/// The keys without the view's (`v:`): how the model lies on the table is
/// no part of its crease pattern, and an import starts front up, unturned.
fn without_view(keys: &[String]) -> Vec<&String> {
    keys.iter().filter(|key| !key.starts_with("v:")).collect()
}

/// Where the authored state's layer order is among the orders its crease
/// pattern folds to, in the engine's enumeration (`Completions::picks`):
/// its index, and how many there are.
fn place_among_imported_orders(fold: &Value, authored: &State) -> (usize, u64) {
    let limits = CompletionLimits::default();
    let pattern = ImportedPattern::new(
        &import_input(fold),
        ImportTarget::Empty {
            start: StartSide::Front,
        },
    )
    .unwrap();
    let completions = pattern.complete(&limits).unwrap();
    let count = completions.count();
    let folded = pattern
        .replay(&WitnessOrder::of_state(authored).unwrap(), &limits)
        .unwrap();
    assert_eq!(
        without_view(&sorted_keys(&folded)),
        without_view(&sorted_keys(authored)),
        "frog-lily.fold folds back to another paper"
    );
    let choice = completions.choice_of(folded.order()).unwrap();
    let (picks, more) = completions.picks(usize::MAX);
    assert!(count.exact && !more);
    let index = picks.iter().position(|pick| *pick == choice).unwrap();
    (index, count.orders)
}

fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap() + "\n"
}

#[test]
fn fs1_is_the_apps_fingerprint() {
    let doc = sequence("fold-examples/petal-fold.osf");
    let (bridge, landed) = replay(&doc);
    for (step, &state) in doc["steps"].as_array().unwrap().iter().zip(&landed) {
        assert_eq!(
            fs1(&bridge.canonical_keys(state).unwrap()),
            step["expect"].as_str().unwrap()
        );
    }
}

#[test]
fn frog_lily_replays_to_its_crease_pattern_which_folds_back_to_it() {
    let regenerate = std::env::var_os("REGENERATE_FROG_LILY").is_some();
    let doc = sequence("cp-instructions/frog-lily.osf");
    let (bridge, landed) = replay(&doc);
    let steps = doc["steps"].as_array().unwrap();
    let fingerprints: Vec<String> = landed
        .iter()
        .map(|&state| fs1(&bridge.canonical_keys(state).unwrap()))
        .collect();
    for (index, (step, fs1)) in steps.iter().zip(&fingerprints).enumerate() {
        assert_eq!(
            step["expect"].as_str(),
            Some(fs1.as_str()),
            "step {} of frog-lily.osf lands another paper than it expects",
            index + 1
        );
    }

    let last = bridge.flat_state(*landed.last().unwrap()).unwrap();
    let fold = crease_pattern(last);
    if regenerate {
        std::fs::write(fixture("cp-instructions/frog-lily.fold"), pretty(&fold)).unwrap();
    }
    let committed = read("cp-instructions/frog-lily.fold");
    assert_eq!(committed, fold, "frog-lily.fold is stale");

    let (index, orders) = place_among_imported_orders(&committed, last);
    eprintln!("frog-lily.fold folds to {orders} layer orders; the authored one is index {index}");
    let keys = sorted_keys(last);
    let authored = json!({
        "sequence": "frog-lily.osf",
        "foldEngineVersion": FOLD_ENGINE_VERSION,
        "steps": steps.iter().zip(&fingerprints).map(|(step, fs1)| json!({
            "id": step["id"],
            "fs1": fs1,
        })).collect::<Vec<_>>(),
        "final": {
            "fs1": fs1(&keys),
            "layerOrder": { "index": index, "of": orders },
            "canonicalKeys": keys,
        },
    });
    if regenerate {
        std::fs::write(
            fixture("cp-instructions/frog-lily.authored.json"),
            pretty(&authored),
        )
        .unwrap();
    }
    assert_eq!(
        read("cp-instructions/frog-lily.authored.json"),
        authored,
        "frog-lily.authored.json is stale"
    );
}
