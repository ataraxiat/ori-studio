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
                Some(position) => format!(
                    "{} ({})",
                    order_name(&s.orders[position]),
                    s.orders[position].plan.status.as_str()
                ),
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
            if let Some(why) = &s.authored_missing {
                let _ = writeln!(out, "The authored order was not tried: {why}.\n");
            }
            let _ = writeln!(
                out,
                "| Order | Choice | Status | Folded M/V | By moves | By bases | By collapse | Unexplained | By eye or approx. | Unresolved | Steps | Time ms | States | Stop reason |"
            );
            let _ = writeln!(
                out,
                "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"
            );
            for order in &s.orders {
                let _ = writeln!(out, "{}", order_row(order));
            }
            let best = match s.best {
                Some(position) => format!(
                    "{}, by the most creases explained by proven named moves, then the fewest steps",
                    order_name(&s.orders[position])
                ),
                None => "none, because every order failed".to_string(),
            };
            let _ = writeln!(out, "\nBest order: {best}.\n");
            stops_section(out, &pattern.meta.name, s);
        }
    }
}

/// "order 3", or "order 5861 (authored)".
fn order_name(order: &OrderReport) -> String {
    if order.authored {
        format!("order {} (authored)", order.index)
    } else {
        format!("order {}", order.index)
    }
}

/// The picture of the state an order's search stopped at, relative to the
/// run directory: `side` is `front` or `back`.
pub fn stop_picture(pattern: &str, index: usize, side: &str) -> String {
    format!(
        "orders/{}/order-{index:02}.stop.{side}.svg",
        sanitize(pattern)
    )
}

pub fn sanitize(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// For each order short of `move_by_move`: the rule that stopped its search
/// and the state where it stopped (spec 8.3 rule 2), or why it failed.
fn stops_section(out: &mut String, pattern: &str, s: &Sequenced) {
    let short: Vec<&OrderReport> = s
        .orders
        .iter()
        .filter(|o| o.plan.status != crate::plan::PlanStatus::MoveByMove)
        .collect();
    if short.is_empty() {
        return;
    }
    let _ = writeln!(out, "| Order | Stopped by | Stopped at | Pictures |");
    let _ = writeln!(out, "| --- | --- | --- | --- |");
    for order in short {
        let p = &order.plan;
        let (by, at, pictures) = match (&p.stop, &p.failure, &p.refusal) {
            (_, Some(failure), _) => (format!("failed: {failure}"), String::new(), String::new()),
            (_, _, Some(refusal)) => (format!("refused: {refusal}"), String::new(), String::new()),
            (Some(stop), None, None) => (
                stop.rule.describe(),
                format!(
                    "`{}` (M {}, V {}, {} faces)",
                    &stop.at.digest[..12.min(stop.at.digest.len())],
                    stop.at.mountains,
                    stop.at.valleys,
                    stop.at.faces
                ),
                format!(
                    "[front]({}), [back]({})",
                    stop_picture(pattern, order.index, "front"),
                    stop_picture(pattern, order.index, "back")
                ),
            ),
            (None, None, None) => (String::new(), String::new(), String::new()),
        };
        let _ = writeln!(out, "| {} | {by} | {at} | {pictures} |", order_name(order));
    }
    out.push('\n');
}

fn order_row(order: &OrderReport) -> String {
    let p = &order.plan;
    let s = &p.summary;
    format!(
        "| {} | {:?} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
        order_name(order),
        order.choice,
        p.status.as_str(),
        s.folded_creases,
        s.by_moves,
        s.by_bases,
        s.by_collapse,
        s.unexplained(),
        p.steps.iter().filter(|step| step.label().is_some()).count(),
        s.unresolved_creases,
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
