//! The step words of the app's plan fixtures, as this crate writes them, in
//! `apps/web/src/cp-workspace/instructions/fixtures/sentences.json`. The web
//! app words a plan in TypeScript (`stepWording.ts`), and its test compares
//! that port with this file, so the two cannot drift apart.
//!
//! The file is compared, never written, unless `UPDATE_PLAN_SENTENCES=1`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use oristudio_sequence::plan::Plan;
use serde_json::{Value, json};

mod support;

const UPDATE: &str = "UPDATE_PLAN_SENTENCES";

fn fixtures() -> PathBuf {
    support::repo_root().join("apps/web/src/cp-workspace/instructions/fixtures")
}

fn words(plan: &Plan) -> Value {
    let creasing: Vec<Value> = plan
        .creasing
        .iter()
        .flat_map(|creasing| {
            creasing.steps().iter().map(|step| {
                json!({
                    "id": step.id.0,
                    "instruction": creasing.instruction(step.id),
                    "description": step.description.as_ref().map(|d| d.sentence()),
                    "label": step.accuracy().label(),
                })
            })
        })
        .collect();
    let steps: Vec<Value> = plan
        .steps
        .iter()
        .map(|step| json!({ "sentences": step.sentences(), "label": step.label() }))
        .collect();
    sorted(json!({ "creasing": creasing, "steps": steps }))
}

/// The value with every object's keys in order. Another workspace crate turns
/// on serde_json's `preserve_order`, and `cargo test --workspace` then keeps
/// each object's keys in the order they were written.
fn sorted(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut entries: Vec<(String, Value)> = map.into_iter().collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            Value::Object(entries.into_iter().map(|(k, v)| (k, sorted(v))).collect())
        }
        Value::Array(items) => Value::Array(items.into_iter().map(sorted).collect()),
        other => other,
    }
}

#[test]
fn the_plan_fixtures_words_match_the_stored_sentences() {
    let mut all = BTreeMap::new();
    let mut names: Vec<PathBuf> = std::fs::read_dir(fixtures())
        .unwrap_or_else(|e| panic!("{e}"))
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.to_string_lossy().ends_with(".plan.json"))
        .collect();
    names.sort();
    for path in &names {
        let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{e}"));
        let plan: Plan =
            serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.strip_suffix(".plan.json"))
            .unwrap_or_else(|| panic!("{}", path.display()))
            .to_string();
        all.insert(name, words(&plan));
    }
    assert!(all.len() >= 5, "{} plan fixtures", all.len());
    let written = serde_json::to_string_pretty(&all).unwrap_or_else(|e| panic!("{e}")) + "\n";
    let stored = fixtures().join("sentences.json");
    if std::env::var(UPDATE).as_deref() == Ok("1") {
        std::fs::write(&stored, &written).unwrap_or_else(|e| panic!("{e}"));
        return;
    }
    let kept = std::fs::read_to_string(&stored).unwrap_or_default();
    assert!(
        kept == written,
        "{} is out of date: rerun with {UPDATE}=1 and commit it",
        stored.display()
    );
}
