//! `report.md`: the per-pattern, per-order table.

use std::fmt::Write;

use crate::fold_input::AssignmentCounts;
use crate::harness::{OrderReport, PatternOutcome, PatternReport, Report, Sequenced};

pub fn to_json(report: &Report) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(report)
}

pub fn to_markdown(report: &Report) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# Crease pattern instructions: harness report\n");
    let _ = writeln!(
        out,
        "Set `{}`. Tool {}, Fold engine {}. Up to {} orders per pattern, {} states and {} ms per order.\n",
        report.set,
        report.tool_version,
        report.engine_version,
        report.orders_requested,
        report.max_states,
        report.time_limit_ms
    );

    let _ = writeln!(out, "| Pattern | Result | Orders | Best order |");
    let _ = writeln!(out, "| --- | --- | --- | --- |");
    for pattern in &report.patterns {
        let _ = writeln!(out, "{}", summary_row(pattern));
    }
    out.push('\n');

    for pattern in &report.patterns {
        pattern_section(&mut out, pattern);
    }
    out
}

fn summary_row(pattern: &PatternReport) -> String {
    let name = &pattern.meta.name;
    match &pattern.outcome {
        PatternOutcome::Missing { reason } => format!("| {name} | missing: {reason} | | |"),
        PatternOutcome::Refused { refusal, .. } => {
            format!("| {name} | refused `{}` | | |", refusal.code)
        }
        PatternOutcome::Sequenced(s) => {
            let best = match s.best {
                Some(index) => format!("{index} ({})", s.orders[index].plan.status.as_str()),
                None => "none (every order failed)".to_string(),
            };
            format!("| {name} | sequenced | {} | {best} |", count_text(s))
        }
    }
}

fn count_text(s: &Sequenced) -> String {
    let at_least = if s.count.exact { "" } else { "at least " };
    let tried = if s.more_orders {
        format!(", {} tried", s.orders.len())
    } else {
        String::new()
    };
    format!("{at_least}{}{tried}", s.count.orders)
}

fn pattern_section(out: &mut String, pattern: &PatternReport) {
    let _ = writeln!(out, "## {}\n", pattern.meta.name);
    let _ = writeln!(out, "Source `{}`.", pattern.meta.source);
    match &pattern.outcome {
        PatternOutcome::Missing { reason } => {
            let _ = writeln!(out, "\nMissing: {reason}.\n");
        }
        PatternOutcome::Refused {
            refusal,
            assignments,
        } => {
            let _ = writeln!(out, "\nRefused at {:?}: {}.", refusal.stage, refusal);
            if let Some(a) = assignments {
                let _ = writeln!(out, "\nLetters: {}.", letters(a));
            }
            out.push('\n');
        }
        PatternOutcome::Sequenced(s) => {
            let _ = writeln!(out, "\nLetters: {}.", letters(&s.assignments));
            let published = pattern
                .meta
                .published_orders
                .map(|n| format!(" Flat-Folder published {n}."))
                .unwrap_or_default();
            let _ = writeln!(
                out,
                "\nLayer orders: {} (enumeration {} ms).{published}\n",
                count_text(s),
                s.forms_ms
            );
            let _ = writeln!(
                out,
                "| Order | Choice | Status | Folded M/V | By moves | By bases | By collapse | Unexplained | Steps | Time ms | States | Stop reason |"
            );
            let _ = writeln!(
                out,
                "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"
            );
            for order in &s.orders {
                let _ = writeln!(out, "{}", order_row(order));
            }
            let best = match s.best {
                Some(index) => format!(
                    "order {index}, by the most creases explained by proven named moves, then the fewest steps"
                ),
                None => "none, because every order failed".to_string(),
            };
            let _ = writeln!(out, "\nBest order: {best}.\n");
        }
    }
}

fn order_row(order: &OrderReport) -> String {
    let p = &order.plan;
    let s = &p.summary;
    format!(
        "| {} | {:?} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
        order.index,
        order.choice,
        p.status.as_str(),
        s.folded_creases,
        s.by_moves,
        s.by_bases,
        s.by_collapse,
        s.unexplained(),
        p.steps.len(),
        s.time_ms,
        s.states_searched,
        s.stop_reason.as_str()
    )
}

fn letters(a: &AssignmentCounts) -> String {
    format!(
        "{} edges: B {}, M {}, V {}, F {}, C {}, J {}, U {}",
        a.edges(),
        a.border,
        a.mountain,
        a.valley,
        a.flat,
        a.cut,
        a.join,
        a.unassigned
    )
}
