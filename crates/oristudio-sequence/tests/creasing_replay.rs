//! Spec 9's never-lie rule for the precreases. A creasing step's words say how
//! much of its line to crease, and the replay creases exactly that much. A
//! point a later step sights from lies, on each crease that defines it, on a
//! part of that crease the replay has made by then: a folder who follows the
//! Fold sequence has a crease there to see.

use std::time::Duration;

use oristudio_fold::{CreaseKind, State};
use oristudio_geometry::Line;
use oristudio_sequence::corpus::{Benchmark, SetRequest};
use oristudio_sequence::creasing::{How, Made, Part, StepId};
use oristudio_sequence::fold_input::read_fold;
use oristudio_sequence::forms::{FinishedForm, FormSet};
use oristudio_sequence::plan::{Locating, Plan, StepKind};
use oristudio_sequence::sequencer::{Limits, plan, reprove};

mod support;

const LIMITS: Limits = Limits {
    max_states: 200,
    time_budget: Duration::from_secs(1_000_000),
};

const NEAR: f64 = 1e-6;

type Point = [f64; 2];

fn forms(text: &str) -> FormSet {
    let pattern = read_fold(text).unwrap_or_else(|e| panic!("{e}"));
    FormSet::enumerate(&pattern, 16, &Default::default()).unwrap_or_else(|e| panic!("{e}"))
}

fn fixture(name: &str) -> String {
    let path = support::repo_root()
        .join("tests/fixtures/flat-folder")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Merged parameter intervals along `line`.
fn merged(mut spans: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (lo, hi) in spans {
        match out.last_mut() {
            Some(last) if lo <= last.1 + NEAR => last.1 = last.1.max(hi),
            _ => out.push((lo, hi)),
        }
    }
    out
}

fn interval(line: &Line, a: Point, b: Point) -> (f64, f64) {
    let (s, t) = (line.parameter(a), line.parameter(b));
    (s.min(t), s.max(t))
}

/// The flat creases and crease marks of `state` along `line`, as intervals,
/// those made at `made_at` only when it is given.
fn creased_on(state: &State, line: &Line, made_at: Option<u32>) -> Vec<(f64, f64)> {
    let vertices = state.vertices();
    let on =
        |a: Point, b: Point| line.distance_to_point(a) < NEAR && line.distance_to_point(b) < NEAR;
    let creases = state
        .creases()
        .iter()
        .filter(|c| matches!(c.kind, CreaseKind::Flat(_)))
        .filter(|c| made_at.is_none_or(|at| c.made_at == at))
        .map(|c| c.vertices.map(|v| vertices[v.0 as usize]))
        .map(|[a, b]| (a, b));
    let marks = state
        .crease_marks()
        .iter()
        .filter(|m| made_at.is_none_or(|at| m.made_at == at))
        .map(|m| (m.a, m.b));
    merged(
        creases
            .chain(marks)
            .filter(|&(a, b)| on(a, b))
            .map(|(a, b)| interval(line, a, b))
            .collect(),
    )
}

fn same_spans(a: &[(f64, f64)], b: &[(f64, f64)]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(x, y)| (x.0 - y.0).abs() < NEAR && (x.1 - y.1).abs() < NEAR)
}

fn show(spans: &[(f64, f64)], line: &Line) -> String {
    spans
        .iter()
        .map(|&(lo, hi)| {
            let [a, b] = [line.point_at(lo), line.point_at(hi)];
            format!("({:.4},{:.4})-({:.4},{:.4})", a[0], a[1], b[0], b[1])
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Every way `plan`, replayed on `form`, creases other than its words say.
fn lies(plan: &Plan, form: &FinishedForm) -> Vec<String> {
    let Some(creasing) = &plan.creasing else {
        return Vec::new();
    };
    let replayed = reprove(plan, form).unwrap_or_else(|e| panic!("final proof: {e}"));
    let step_of = |index: usize| match plan.steps[index].locating() {
        Some(Locating::Construction { step, .. })
            if matches!(plan.steps[index].kind(), StepKind::Precrease { .. }) =>
        {
            *step
        }
        _ => None,
    };
    let before = |id: StepId| {
        let index = (0..plan.steps.len())
            .find(|&i| step_of(i).is_none_or(|s| s.0 >= id.0))
            .unwrap_or(plan.steps.len());
        &replayed.states[index]
    };
    let mut out = Vec::new();
    for step in creasing.steps() {
        let claimed = match &step.made {
            Made::Whole => creasing
                .sheet()
                .clip(&step.line)
                .map(|(a, b)| vec![interval(&step.line, a, b)])
                .unwrap_or_default(),
            Made::Pinches { spans } => spans
                .iter()
                .map(|[a, b]| interval(&step.line, *a, *b))
                .collect(),
        };
        let claimed = merged(claimed);
        let replayed_spans = merged(
            (0..plan.steps.len())
                .filter(|&i| step_of(i) == Some(step.id))
                .flat_map(|i| {
                    let after = &replayed.states[i + 1];
                    creased_on(after, &step.line, Some(after.step()))
                })
                .collect(),
        );
        if !same_spans(&claimed, &replayed_spans) {
            out.push(format!(
                "step {} ({:?}, {}) words {} but the replay creases {}",
                step.id.0,
                step.role,
                match step.made {
                    Made::Whole => "whole",
                    Made::Pinches { .. } => "pinches",
                },
                show(&claimed, &step.line),
                show(&replayed_spans, &step.line),
            ));
        }
        let inputs = match &step.how {
            How::Exact { construction } | How::Approximate { construction, .. } => {
                construction.inputs()
            }
            _ => &[],
        };
        let paper = before(step.id);
        for input in inputs {
            let Part::Point { letter, at } = input else {
                continue;
            };
            let Some(mark) = creasing.marks().iter().find(|m| m.letter == *letter) else {
                out.push(format!("step {}: no mark {}", step.id.0, letter.name()));
                continue;
            };
            for through in &mark.through {
                let Part::Crease {
                    made_by: Some(by),
                    segment,
                } = through
                else {
                    continue;
                };
                let Some(line) = Line::from_points(segment[0], segment[1]) else {
                    continue;
                };
                let t = line.parameter(*at);
                let seen = creased_on(paper, &line, None)
                    .iter()
                    .any(|&(lo, hi)| lo - NEAR <= t && t <= hi + NEAR);
                if !seen {
                    out.push(format!(
                        "step {} sights point {} on the crease from step {}, which the replay has not creased there",
                        step.id.0,
                        letter.name(),
                        by.0
                    ));
                }
            }
        }
    }
    out
}

fn assert_honest(name: &str, form: &FinishedForm, limits: &Limits) {
    let plan = plan(form, limits, &support::StepClock::new());
    let found = lies(&plan, form);
    assert!(
        found.is_empty(),
        "{name} ({}): {} lies\n{}",
        plan.status.as_str(),
        found.len(),
        found.join("\n")
    );
}

#[test]
fn the_kabutos_precreases_crease_what_their_words_say() {
    let set = forms(&support::kabuto_fixture());
    let form = set.form(0).unwrap_or_else(|e| panic!("{e}"));
    assert_honest("kabuto order 0", &form, &LIMITS);
}

#[test]
fn r069_s07s_precreases_crease_what_their_words_say() {
    let set = forms(&fixture("r069-s07.fold"));
    let form = set.form(0).unwrap_or_else(|e| panic!("{e}"));
    assert_honest("r069-s07 order 0", &form, &LIMITS);
}

/// The four benchmarks, the first order of each, from the corpus.
#[test]
#[ignore = "needs CP_INSTRUCTIONS_CORPUS and runs the sequencer on every benchmark: run with --ignored"]
fn the_benchmarks_precreases_crease_what_their_words_say() {
    let corpus = support::corpus();
    let mut failures = Vec::new();
    for benchmark in Benchmark::ALL {
        let resolved = corpus
            .resolve(&SetRequest::Named(vec![benchmark]), None)
            .unwrap_or_else(|e| panic!("{e}"));
        let Some(source) = resolved.sources.first() else {
            failures.push(format!("{}: not found", benchmark.name()));
            continue;
        };
        let text = std::fs::read_to_string(&source.path).unwrap_or_else(|e| panic!("{e}"));
        let form = forms(&text).form(0).unwrap_or_else(|e| panic!("{e}"));
        let plan = plan(&form, &Limits::default(), &support::StepClock::new());
        let found = lies(&plan, &form);
        eprintln!(
            "{} ({}): {} lies",
            benchmark.name(),
            plan.status.as_str(),
            found.len()
        );
        if !found.is_empty() {
            failures.push(format!("{}:\n{}", benchmark.name(), found.join("\n")));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
