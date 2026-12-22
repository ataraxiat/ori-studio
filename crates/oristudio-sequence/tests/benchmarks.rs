//! The move-by-move gate (spec 8.3), one test per benchmark.
//!
//! They are ignored so a plain `cargo test` stays green while nothing is
//! implemented; `-- --ignored` runs them and they fail until the sequencer
//! earns each pass.

use oristudio_sequence::corpus::{Benchmark, SetRequest};
use oristudio_sequence::gate;
use oristudio_sequence::harness::{PatternMeta, PatternRun, RunConfig, run_text};

mod support;

fn run(benchmark: Benchmark) -> PatternRun {
    let corpus = support::corpus();
    let resolved = corpus
        .resolve(&SetRequest::Named(vec![benchmark]), None)
        .expect("resolve the benchmark");
    let meta = |name: &str, source: String| PatternMeta {
        name: name.to_string(),
        source,
        published_orders: benchmark.published_orders(),
        authored_order: benchmark.authored_order(),
    };
    if let Some(missing) = resolved.missing.first() {
        return PatternRun::missing(
            meta(benchmark.name(), String::new()),
            missing.reason.clone(),
        );
    }
    let source = resolved
        .sources
        .first()
        .expect("a source or a missing entry");
    let text = std::fs::read_to_string(&source.path)
        .unwrap_or_else(|e| panic!("{}: {e}", source.path.display()));
    run_text(
        meta(benchmark.name(), source.path.display().to_string()),
        &text,
        &RunConfig::default(),
        &support::StepClock::new(),
    )
}

fn gate_verdict(benchmark: Benchmark) -> Result<&'static str, String> {
    let run = run(benchmark);
    gate::evaluate(benchmark, &run.report).map(|_| "pass")
}

#[test]
#[ignore = "benchmark gate: run with --ignored"]
fn kabuto_is_move_by_move() {
    assert_eq!(gate_verdict(Benchmark::Kabuto), Ok("pass"));
}

#[test]
#[ignore = "benchmark gate: run with --ignored"]
fn crane_is_move_by_move() {
    assert_eq!(gate_verdict(Benchmark::Crane), Ok("pass"));
}

#[test]
#[ignore = "benchmark gate: run with --ignored"]
fn frog_lily_is_move_by_move() {
    assert_eq!(gate_verdict(Benchmark::FrogLily), Ok("pass"));
}

#[test]
#[ignore = "benchmark gate: run with --ignored"]
fn modern_is_move_by_move_or_collapse_then_two_moves() {
    assert_eq!(gate_verdict(Benchmark::Modern), Ok("pass"));
}
