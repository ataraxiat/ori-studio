//! `cp-instructions-decision`: read the reports of one decision run and print
//! the facts spec 8.3 decides on: each benchmark's move-by-move gate, the
//! slowest order, and the mean share of folded creases that proven named
//! moves explain, for the benchmarks, the held-out set and the broad run. A
//! run built without `move-search` is checked against the guided-collapse
//! gate of spec 8.4 instead.
//!
//! usage: cp-instructions-decision <run dir>
//! The run directory holds `benchmarks/report.json`, `held-out/report.json`
//! and, optionally, `broad/report.json`.

use std::path::Path;
use std::process::ExitCode;

use oristudio_sequence::corpus::Benchmark;
use oristudio_sequence::gate::{self, TIME_LIMIT_MS};
use oristudio_sequence::harness::{PatternOutcome, PatternReport, Report};
use oristudio_sequence::plan::{Plan, PlanStatus};

fn main() -> ExitCode {
    let Some(dir) = std::env::args().nth(1) else {
        eprintln!("usage: cp-instructions-decision <run dir>");
        return ExitCode::from(2);
    };
    match run(Path::new(&dir)) {
        Ok(text) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn read(path: &Path) -> Result<Report, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

fn best(pattern: &PatternReport) -> Option<&Plan> {
    match &pattern.outcome {
        PatternOutcome::Sequenced(s) => s.best.and_then(|i| s.orders.get(i)).map(|o| &o.plan),
        _ => None,
    }
}

fn share(plan: Option<&Plan>) -> f64 {
    match plan {
        Some(p) if p.summary.folded_creases > 0 => {
            p.summary.by_moves as f64 / p.summary.folded_creases as f64
        }
        _ => 0.0,
    }
}

fn slowest(pattern: &PatternReport) -> u64 {
    match &pattern.outcome {
        PatternOutcome::Sequenced(s) => s
            .orders
            .iter()
            .map(|o| o.plan.summary.time_ms)
            .max()
            .unwrap_or(0),
        _ => 0,
    }
}

fn status(plan: Option<&Plan>) -> &'static str {
    plan.map_or("none", |p| p.status.as_str())
}

fn mean(xs: &[f64]) -> f64 {
    if xs.is_empty() {
        0.0
    } else {
        xs.iter().sum::<f64>() / xs.len() as f64
    }
}

fn run(dir: &Path) -> Result<String, String> {
    use std::fmt::Write;
    let benchmarks = read(&dir.join("benchmarks/report.json"))?;
    let held_out = read(&dir.join("held-out/report.json"))?;
    let broad_path = dir.join("broad/report.json");
    let broad = broad_path.exists().then(|| read(&broad_path)).transpose()?;

    let mut out = String::new();
    let _ = writeln!(out, "# Decision run: {}\n", dir.display());
    let _ = writeln!(
        out,
        "Limits: {} states and {} ms per order, up to {} orders.\n",
        benchmarks.max_states, benchmarks.time_limit_ms, benchmarks.orders_requested
    );
    let guided = !benchmarks.move_search;
    let _ = writeln!(
        out,
        "## Benchmarks ({})\n",
        if guided {
            "guided-collapse gate, spec 8.4; built without move-search"
        } else {
            "move-by-move gate"
        }
    );
    let _ = writeln!(
        out,
        "| Benchmark | Gate | Best status | Named-move share | Slowest order ms | Why not |"
    );
    let _ = writeln!(out, "| --- | --- | --- | --- | --- | --- |");
    let mut bench_shares = Vec::new();
    let mut all_pass = true;
    let mut slowest_ms = 0;
    for benchmark in Benchmark::ALL {
        let Some(pattern) = benchmarks
            .patterns
            .iter()
            .find(|p| p.meta.name == benchmark.name())
        else {
            all_pass = false;
            let _ = writeln!(
                out,
                "| {} | fail | none | 0 | 0 | not in report |",
                benchmark.name()
            );
            bench_shares.push(0.0);
            continue;
        };
        let verdict = if guided {
            gate::evaluate_guided(pattern)
        } else {
            gate::evaluate(benchmark, pattern)
        };
        all_pass &= verdict.is_ok();
        let plan = best(pattern);
        let s = share(plan);
        bench_shares.push(s);
        let ms = slowest(pattern);
        slowest_ms = slowest_ms.max(ms);
        let _ = writeln!(
            out,
            "| {} | {} | {} | {:.3} | {} | {} |",
            benchmark.name(),
            if verdict.is_ok() { "pass" } else { "fail" },
            status(plan),
            s,
            ms,
            verdict.err().unwrap_or_default().replace('|', "/")
        );
    }
    let bench_mean = mean(&bench_shares);

    let _ = writeln!(out, "\n## Held-out set\n");
    let _ = writeln!(
        out,
        "| Pattern | Best status | Named-move share | Slowest order ms |"
    );
    let _ = writeln!(out, "| --- | --- | --- | --- |");
    let mut held_shares = Vec::new();
    for pattern in &held_out.patterns {
        let plan = best(pattern);
        let s = share(plan);
        held_shares.push(s);
        let _ = writeln!(
            out,
            "| {} | {} | {:.3} | {} |",
            pattern.meta.name,
            status(plan),
            s,
            slowest(pattern)
        );
    }
    let held_mean = mean(&held_shares);

    let _ = writeln!(
        out,
        "\n## Spec {} facts\n",
        if guided { "8.4" } else { "8.3" }
    );
    let _ = writeln!(
        out,
        "- Every benchmark passes the {} gate: {all_pass}.",
        if guided {
            "guided-collapse"
        } else {
            "move-by-move"
        }
    );
    let _ = writeln!(
        out,
        "- Slowest benchmark order: {slowest_ms} ms (limit {TIME_LIMIT_MS} ms): {}.",
        if slowest_ms <= TIME_LIMIT_MS {
            "within"
        } else {
            "over"
        }
    );
    let _ = writeln!(
        out,
        "- Mean named-move share: benchmarks {bench_mean:.3}, held-out {held_mean:.3}; held-out is at least half of the benchmark mean: {}.",
        held_mean >= bench_mean / 2.0
    );

    if let Some(broad) = broad {
        let mut counts = std::collections::BTreeMap::<&str, usize>::new();
        let mut shares = Vec::new();
        let mut first_step = 0;
        let mut finished = 0;
        for pattern in &broad.patterns {
            let plan = best(pattern);
            let key = match (&pattern.outcome, plan) {
                (PatternOutcome::Missing { .. }, _) => "missing",
                (PatternOutcome::Refused { .. }, _) => "refused",
                (_, Some(p)) => p.status.as_str(),
                (_, None) => "failed",
            };
            *counts.entry(key).or_default() += 1;
            if plan.is_some_and(|p| p.summary.by_moves > 0) {
                first_step += 1;
            }
            if plan.is_some_and(|p| p.status == PlanStatus::MoveByMove) {
                finished += 1;
            }
            shares.push(share(plan));
        }
        let _ = writeln!(out, "\n## Broad run ({} patterns)\n", broad.patterns.len());
        for (k, v) in &counts {
            let _ = writeln!(out, "- {k}: {v}");
        }
        let _ = writeln!(
            out,
            "- Finished move by move: {finished}. At least one proven named move: {first_step}. Mean named-move share: {:.3}.",
            mean(&shares)
        );
        let _ = writeln!(
            out,
            "- Baseline (spec 5, an estimate for the removed sequencer): at most 5 of 748 finished, no first step on 510."
        );
    }
    Ok(out)
}
