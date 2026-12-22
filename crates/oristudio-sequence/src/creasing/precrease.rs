//! Group 2 (spec 6.5): lines precreased on the flat sheet, exactly.
//!
//! The References planner runs on the lines handed in and no others
//! ([`Planner::from_lines`], then [`Planner::plan_without_reference_finder`]
//! and [`Planner::sequence`]). Its steps become this crate's
//! [`CreasingStep`]s: the construction names edges, corners, creases and
//! lettered points, and the helper creases and pinches it needed stay in the
//! plan.
//!
//! A line the planner leaves unsolved falls to group 3 and is appended after the
//! exact steps, labelled. It cannot be cited by a step before it, because an
//! exact step can cite only exact references ([`super::model`]).
//!
//! What "unsolved" looks like in the planner: [`Status::PartialUnsolved`] (or
//! `PartialOffLattice`), the line absent from `steps` and present in
//! `findings` with [`FindingReason::Unsolved`] or `OffLattice`, and counted in
//! `totals.unsolved`. This planner is the native one, which runs without
//! ReferenceFinder: where the browser's driver would ask ReferenceFinder for a
//! construction, this stops. So a line left unsolved here may have an exact
//! construction in the app, and the count of lines that fall to group 3 is a
//! ceiling, not a measurement.

use oristudio_geometry::{Line, Sheet};
use oristudio_precrease::clock::{Clock, frozen_clock};
use oristudio_precrease::planner::{Planner, PlannerOptions};
use oristudio_precrease::sequence::{Sequence, Step, StepKind};
use oristudio_precrease::{Extent, Ref, Side, Witness};

use super::judge;
use super::model::{
    BuildError, CreasingError, CreasingPlan, ExactPart, ExactRef, Made, PaperSide, PlanBuilder,
    Point, Role, StepSpec,
};

/// A line the caller wants creased on the flat sheet, with the caller's own tag
/// for it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Requested {
    pub line: Line,
    pub tag: u32,
}

impl Requested {
    /// The line through two sheet points.
    pub fn through(a: Point, b: Point, tag: u32) -> Option<Requested> {
        Line::from_points(a, b).map(|line| Requested { line, tag })
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PrecreaseOptions {
    /// Read by the planner's budgets. The default never advances, so a plan is
    /// the same every time; a caller that wants a time limit passes a real
    /// clock (the planner's own default is `oristudio_precrease::default_clock`).
    pub clock: Clock,
    pub stuck_budget_ms: f64,
    pub total_budget_ms: f64,
    /// A closest construction farther than this from its line, as a
    /// percentage of the paper's side, is not worth showing: the step is "By
    /// eye". Tunable (spec 12).
    pub approximate_limit_percent: f64,
}

impl Default for PrecreaseOptions {
    fn default() -> Self {
        PrecreaseOptions {
            clock: frozen_clock(),
            stuck_budget_ms: 4_000.0,
            total_budget_ms: 30_000.0,
            approximate_limit_percent: 3.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum PrecreaseError {
    #[error("the planner refused: {0}")]
    Planner(String),
    #[error("the plan broke its own rules: {0}")]
    Plan(#[from] CreasingError),
    #[error("a step could not be built: {0}")]
    Build(#[from] BuildError),
}

/// A wanted line and every tag that asked for it.
struct Wanted {
    line: Line,
    tags: Vec<u32>,
}

/// Plan the precreases of `requested` on `sheet`: exact steps in the order they
/// are made, then the lines that fell to group 3, each labelled.
pub fn plan_precreases(
    sheet: Sheet,
    requested: &[Requested],
    options: &PrecreaseOptions,
) -> Result<CreasingPlan, PrecreaseError> {
    let mut builder = PlanBuilder::new(sheet);
    let wanted = sort_requests(&mut builder, requested);
    let lines: Vec<Line> = wanted.iter().map(|w| w.line).collect();

    let planner_options = PlannerOptions {
        clock: options.clock,
        stuck_budget_ms: options.stuck_budget_ms,
        total_budget_ms: options.total_budget_ms,
        sequence_budget_ms: 0.0,
        ..PlannerOptions::default()
    };
    let mut planner = Planner::from_lines(sheet, &lines, planner_options);
    planner
        .plan_without_reference_finder()
        .map_err(|e| PrecreaseError::Planner(e.to_string()))?;
    let sequence = planner.sequence(false);

    let mut solved = vec![false; wanted.len()];
    let mut made: Vec<(u32, Option<ExactRef>)> = Vec::new();
    for step in &sequence.steps {
        let converted = convert(&mut builder, &sequence, step, &made, &wanted)?;
        if converted.is_some() && step.kind == StepKind::Cp {
            for &id in &step.cp_line_ids {
                if let Some(slot) = (id as usize).checked_sub(1).and_then(|i| solved.get_mut(i)) {
                    *slot = true;
                }
            }
        }
        made.push((step.id, converted));
    }

    for (index, w) in wanted.iter().enumerate() {
        if solved[index] {
            continue;
        }
        let Some((a, b)) = sheet.clip(&w.line) else {
            continue;
        };
        let spec = StepSpec {
            role: Role::Target,
            line: w.line,
            segment: [a, b],
            made: Made::Whole,
            side: PaperSide::Front,
            for_lines: w.tags.clone(),
            unfindable_marks: Vec::new(),
        };
        match judge::closest(&mut builder, &w.line, options.approximate_limit_percent) {
            Some(found) => builder.push_approximate(spec, found.axiom, found.root, found.inputs)?,
            None => builder.push_by_eye(spec)?,
        }
    }
    Ok(builder.finish()?)
}

/// The distinct lines to plan, the edges and off-sheet lines set aside.
fn sort_requests(builder: &mut PlanBuilder, requested: &[Requested]) -> Vec<Wanted> {
    let sheet = *builder.sheet();
    let mut wanted: Vec<Wanted> = Vec::new();
    for request in requested {
        if sheet.edge_of(&request.line).is_some() {
            builder.note_free(request.tag);
        } else if !sheet.crosses(&request.line) {
            builder.note_off_sheet(request.tag);
        } else if let Some(same) = wanted.iter_mut().find(|w| w.line.approx_eq(&request.line)) {
            same.tags.push(request.tag);
        } else {
            wanted.push(Wanted {
                line: request.line,
                tags: vec![request.tag],
            });
        }
    }
    wanted
}

/// Turn one planner step into a step of the plan, when its construction can be
/// written from references that are exact. `made` pairs each earlier planner
/// step with the reference it became, if it did.
fn convert(
    builder: &mut PlanBuilder,
    sequence: &Sequence,
    step: &Step,
    made: &[(u32, Option<ExactRef>)],
    wanted: &[Wanted],
) -> Result<Option<ExactRef>, PrecreaseError> {
    let spec = StepSpec {
        role: if step.kind == StepKind::Cp {
            Role::Target
        } else {
            Role::Helper
        },
        line: step.line,
        segment: step.segment,
        made: match &step.extent {
            Extent::Full => Made::Whole,
            Extent::Pinches { spans } => Made::Pinches {
                spans: spans.clone(),
            },
        },
        side: match step.side {
            Side::Front => PaperSide::Front,
            Side::Back => PaperSide::Back,
        },
        for_lines: step
            .cp_line_ids
            .iter()
            .filter_map(|id| wanted.get((*id as usize).checked_sub(1)?))
            .flat_map(|w| w.tags.iter().copied())
            .collect(),
        unfindable_marks: if step.marks_exist {
            Vec::new()
        } else {
            step.missing_marks.clone()
        },
    };

    if step.kind == StepKind::Press {
        let along = made
            .iter()
            .zip(&sequence.steps)
            .find(|(_, earlier)| {
                earlier.kind != StepKind::Press && earlier.line.approx_eq(&step.line)
            })
            .and_then(|((_, reference), _)| *reference);
        return Ok(match along {
            Some(along) => Some(builder.push_press(spec, along)?),
            None => None,
        });
    }

    let chosen = step.chosen.and_then(|i| step.witnesses.get(i));
    let others = step
        .witnesses
        .iter()
        .enumerate()
        .filter(|(i, _)| Some(*i) != step.chosen)
        .map(|(_, w)| w);
    for witness in chosen.into_iter().chain(others) {
        // Marks are added to the plan as the witness is read, and a witness that
        // fails after one leaves it behind: a mark is true wherever it is
        // found, so an unused one is harmless.
        let Some(inputs) = witness_parts(builder, sequence, made, witness) else {
            continue;
        };
        if let Ok(reference) = builder.push_exact(spec.clone(), witness.axiom, witness.root, inputs)
        {
            return Ok(Some(reference));
        }
    }
    Ok(None)
}

/// The witness's references as exact parts of the plan so far.
fn witness_parts(
    builder: &mut PlanBuilder,
    sequence: &Sequence,
    made: &[(u32, Option<ExactRef>)],
    witness: &Witness,
) -> Option<Vec<ExactPart>> {
    witness
        .inputs
        .iter()
        .map(|reference| match *reference {
            Ref::Edge { side, .. } => Some(builder.edge(side)),
            Ref::Corner { corner, .. } => Some(builder.corner(corner)),
            Ref::Line { id } => line_part(builder, sequence, made, id),
            Ref::Point { id } => {
                let point = sequence.points.iter().find(|p| p.id == id)?;
                let through: Vec<ExactPart> = point
                    .lines
                    .iter()
                    .filter_map(|&line| line_part(builder, sequence, made, line))
                    .collect();
                builder.mark(point.p, &through).ok()
            }
        })
        .collect()
}

/// A state line as a part: a sheet edge, or the crease of a step that was made
/// exactly and before this one.
fn line_part(
    builder: &PlanBuilder,
    sequence: &Sequence,
    made: &[(u32, Option<ExactRef>)],
    line: usize,
) -> Option<ExactPart> {
    if let Some(side) = Sheet::EDGE_SIDES.get(line).copied() {
        return Some(builder.edge(side));
    }
    let step = sequence.lines.iter().find(|l| l.id == line)?.step?;
    let reference = made
        .iter()
        .find(|(id, _)| *id == step)
        .and_then(|(_, r)| *r)?;
    builder.crease(reference).ok()
}
