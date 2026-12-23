//! What a located crease is, and the plan that holds the creases made on the
//! flat sheet.
//!
//! # The label is the construction
//!
//! A step's [`How`] is one of four things, and the accuracy label is read from
//! it, never stored beside it: an exact construction, a press along a crease
//! already made, the closest construction found with its error, or "by eye".
//! A step cannot be exact and carry an error, or approximate and carry no
//! label, because there is nowhere to write that down.
//!
//! # An exact step can only cite exact references
//!
//! [`PlanBuilder`] is the only way to a flat plan. It hands out an [`ExactRef`]
//! for each step that is exact, and an [`ExactPart`] can be made only from a
//! sheet edge, a sheet corner, an `ExactRef`, or a mark found by two exact
//! lines. Its `push_*` methods take `ExactPart`s, so a step made by eye or by
//! an approximate construction has no `ExactRef` to cite and nothing later can
//! build on it. A plan read back from JSON has no such tokens, so reading
//! re-runs the same check ([`CreasingPlan::validate`]) over every step, and
//! also rebuilds each exact construction from its parts and checks it lands on
//! the step's line.
//!
//! Approximate constructions cite exact references only. Their error is then
//! the whole error: it does not hide an earlier one.

use oristudio_geometry::construct::line_residual;
use oristudio_geometry::{CornerName, EdgeSide, Line, Sheet, TOL};
use serde::{Deserialize, Serialize};

use super::wording::{self, WordingError};

pub type Point = [f64; 2];
pub type Segment = [Point; 2];

/// A step's number, from 1, in the order the plan lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StepId(pub u32);

/// A lettered point: 0 is `A`, 25 is `Z`, then `A2`, `B2`, and so on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PointLetter(pub u16);

impl PointLetter {
    pub fn name(self) -> String {
        let letter = char::from(b'A' + (self.0 % 26) as u8);
        match self.0 / 26 {
            0 => letter.to_string(),
            round => format!("{letter}{}", round + 1),
        }
    }
}

/// Hands out letters to points, one per place.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lettering {
    places: Vec<Point>,
}

impl Lettering {
    pub fn new() -> Lettering {
        Lettering::default()
    }

    /// The letter of the point at `at`, giving it the next one if it has none.
    pub fn letter_for(&mut self, at: Point) -> PointLetter {
        let near = |p: &Point| (p[0] - at[0]).abs() <= TOL && (p[1] - at[1]).abs() <= TOL;
        let index = match self.places.iter().position(near) {
            Some(index) => index,
            None => {
                self.places.push(at);
                self.places.len() - 1
            }
        };
        PointLetter(index as u16)
    }
}

/// What a sentence names. The geometry is for the diagram, which draws the
/// part; the sentence uses only its name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Part {
    /// An edge of the paper. `side` names it on the flat sheet.
    Edge {
        side: Option<EdgeSide>,
        segment: Segment,
    },
    /// A corner of the paper. `corner` names it on the flat sheet.
    Corner {
        corner: Option<CornerName>,
        at: Point,
    },
    /// A crease already on the paper; `made_by` is the step that made it.
    Crease {
        made_by: Option<StepId>,
        segment: Segment,
    },
    /// A lettered point.
    Point { letter: PointLetter, at: Point },
    /// A flap that is on top as the paper lies, named by a point on it.
    Flap { at: Point },
}

impl Part {
    pub fn is_line(&self) -> bool {
        matches!(self, Part::Edge { .. } | Part::Crease { .. })
    }

    pub fn is_point(&self) -> bool {
        matches!(self, Part::Corner { .. } | Part::Point { .. })
    }

    /// The line a line part lies on.
    pub fn line(&self) -> Option<Line> {
        match self {
            Part::Edge { segment, .. } | Part::Crease { segment, .. } => {
                Line::from_points(segment[0], segment[1])
            }
            _ => None,
        }
    }

    /// The two ends of an edge or crease part.
    pub fn segment(&self) -> Option<Segment> {
        match self {
            Part::Edge { segment, .. } | Part::Crease { segment, .. } => Some(*segment),
            _ => None,
        }
    }

    /// Where a point part is.
    pub fn at(&self) -> Option<Point> {
        match self {
            Part::Corner { at, .. } | Part::Point { at, .. } => Some(*at),
            _ => None,
        }
    }

    /// How a sentence names it.
    pub fn name(&self) -> String {
        match self {
            Part::Edge {
                side: Some(side), ..
            } => format!("the {} edge", side_word(*side)),
            Part::Edge { side: None, .. } => "the edge".to_string(),
            Part::Corner {
                corner: Some(corner),
                ..
            } => format!("the {} corner", corner_words(*corner)),
            Part::Corner { corner: None, .. } => "the corner".to_string(),
            Part::Crease {
                made_by: Some(step),
                ..
            } => format!("the crease from step {}", step.0),
            Part::Crease { made_by: None, .. } => "the crease".to_string(),
            Part::Point { letter, .. } => format!("point {}", letter.name()),
            Part::Flap { .. } => "the visible flap".to_string(),
        }
    }
}

fn side_word(side: EdgeSide) -> &'static str {
    match side {
        EdgeSide::Left => "left",
        EdgeSide::Right => "right",
        EdgeSide::Bottom => "bottom",
        EdgeSide::Top => "top",
    }
}

fn corner_words(corner: CornerName) -> &'static str {
    match corner {
        CornerName::Sw => "bottom-left",
        CornerName::Se => "bottom-right",
        CornerName::Nw => "top-left",
        CornerName::Ne => "top-right",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    Point,
    Line,
}

fn slots(axiom: u8) -> Option<&'static [Slot]> {
    use Slot::{Line, Point};
    Some(match axiom {
        1 | 2 => &[Point, Point],
        3 => &[Line, Line],
        4 => &[Point, Line],
        5 => &[Point, Point, Line],
        6 => &[Point, Line, Point, Line],
        7 => &[Point, Line, Line],
        _ => return None,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ConstructionError {
    #[error("there is no axiom O{0}")]
    NoSuchAxiom(u8),
    #[error("axiom O{axiom} takes {expected} references, not {found}")]
    Arity {
        axiom: u8,
        expected: usize,
        found: usize,
    },
    #[error("reference {slot} of axiom O{axiom} is the wrong kind of part")]
    WrongPart { axiom: u8, slot: usize },
}

/// A fold made from references, in the axiom's own slot order: O1 and O2
/// `[p, q]`; O3 `[m1, m2]`; O4 `[p, m]`; O5 `[pivot, p, m1]`; O6
/// `[p1, m1, p2, m2]`; O7 `[p, m1, m2]`. Points are corners and lettered
/// points; lines are edges and creases.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "ConstructionWire")]
pub struct Construction {
    axiom: u8,
    inputs: Vec<Part>,
    root: u8,
}

#[derive(Deserialize)]
struct ConstructionWire {
    axiom: u8,
    inputs: Vec<Part>,
    #[serde(default)]
    root: u8,
}

impl TryFrom<ConstructionWire> for Construction {
    type Error = ConstructionError;

    fn try_from(wire: ConstructionWire) -> Result<Construction, ConstructionError> {
        Construction::new(wire.axiom, wire.inputs, wire.root)
    }
}

impl Construction {
    pub fn new(axiom: u8, inputs: Vec<Part>, root: u8) -> Result<Construction, ConstructionError> {
        let expected = slots(axiom).ok_or(ConstructionError::NoSuchAxiom(axiom))?;
        if expected.len() != inputs.len() {
            return Err(ConstructionError::Arity {
                axiom,
                expected: expected.len(),
                found: inputs.len(),
            });
        }
        for (slot, (kind, part)) in expected.iter().zip(&inputs).enumerate() {
            let fits = match kind {
                Slot::Point => part.is_point(),
                Slot::Line => part.is_line(),
            };
            if !fits {
                return Err(ConstructionError::WrongPart { axiom, slot });
            }
        }
        Ok(Construction {
            axiom,
            inputs,
            root,
        })
    }

    pub fn axiom(&self) -> u8 {
        self.axiom
    }

    pub fn inputs(&self) -> &[Part] {
        &self.inputs
    }

    pub fn root(&self) -> u8 {
        self.root
    }

    /// The construction as the geometry crate runs it, in the sheet frame.
    pub fn geometry(&self) -> Option<oristudio_geometry::Construction> {
        use oristudio_geometry::Construction as G;
        let point = |i: usize| self.inputs.get(i).and_then(Part::at);
        let line = |i: usize| self.inputs.get(i).and_then(Part::line);
        Some(match self.axiom {
            1 => G::O1 {
                p: point(0)?,
                q: point(1)?,
            },
            2 => G::O2 {
                p: point(0)?,
                q: point(1)?,
            },
            3 => G::O3 {
                m1: line(0)?,
                m2: line(1)?,
            },
            4 => G::O4 {
                p: point(0)?,
                m: line(1)?,
            },
            5 => G::O5 {
                pivot: point(0)?,
                p: point(1)?,
                m1: line(2)?,
            },
            6 => G::O6 {
                p1: point(0)?,
                m1: line(1)?,
                p2: point(2)?,
                m2: line(3)?,
            },
            7 => G::O7 {
                p: point(0)?,
                m1: line(1)?,
                m2: line(2)?,
            },
            _ => return None,
        })
    }

    /// The instruction, in the allowed terms.
    pub fn sentence(&self) -> String {
        let n = |i: usize| self.inputs[i].name();
        let text = match self.axiom {
            1 => format!("Crease through {} and {}", n(0), n(1)),
            2 => format!("Fold {} onto {}", n(0), n(1)),
            3 => format!("Fold {} onto {}", n(0), n(1)),
            4 => format!("Fold through {}, with {} folded onto itself", n(0), n(1)),
            5 => format!(
                "Fold {} onto {}, with the crease passing through {}",
                n(1),
                n(2),
                n(0)
            ),
            6 => format!(
                "Fold {} onto {} and {} onto {} together",
                n(0),
                n(1),
                n(2),
                n(3)
            ),
            _ => format!(
                "Fold {} onto {}, with {} folded onto itself",
                n(0),
                n(1),
                n(2)
            ),
        };
        format!("{text}.")
    }
}

/// How a crease is located, and how sure that is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum How {
    /// A construction that lands exactly on the line.
    Exact { construction: Construction },
    /// More crease along a crease already made, so a later step can find a
    /// mark on it. Exact because it repeats an exact line.
    Press { along: Part },
    /// The closest construction found. `error_percent` is how far it lands from
    /// the line, as a percentage of the paper's longer side.
    Approximate {
        construction: Construction,
        error_percent: f64,
    },
    /// No construction worth showing: the diagram shows the target.
    ByEye,
}

impl How {
    pub fn accuracy(&self) -> Accuracy {
        match self {
            How::Exact { .. } | How::Press { .. } => Accuracy::Exact,
            How::Approximate { error_percent, .. } => Accuracy::Approximate {
                error_percent: *error_percent,
            },
            How::ByEye => Accuracy::ByEye,
        }
    }

    pub fn is_exact(&self) -> bool {
        matches!(self.accuracy(), Accuracy::Exact)
    }

    /// The instruction sentence; none for a fold by eye, whose step shows the
    /// target instead.
    pub fn sentence(&self) -> Option<String> {
        match self {
            How::Exact { construction } | How::Approximate { construction, .. } => {
                Some(construction.sentence())
            }
            How::Press { along } => Some(format!(
                "Press {} a little further, where the next fold meets it.",
                along.name()
            )),
            How::ByEye => None,
        }
    }
}

/// The label a step shows.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "accuracy", rename_all = "snake_case")]
pub enum Accuracy {
    Exact,
    Approximate { error_percent: f64 },
    ByEye,
}

impl Accuracy {
    /// The words on the step: none when it is exact.
    pub fn label(&self) -> Option<String> {
        match self {
            Accuracy::Exact => None,
            Accuracy::Approximate { error_percent } => Some(format!(
                "Approximate: about {error_percent:.1}% of the paper's side off"
            )),
            Accuracy::ByEye => Some("By eye".to_string()),
        }
    }
}

/// What a fold's description says about where the crease is, after the
/// construction that finds it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Description {
    /// The crease meets `edge`, `numerator / denominator` of the way along it
    /// from `from`.
    Fraction {
        numerator: u32,
        denominator: u32,
        edge: Part,
        from: Part,
    },
}

impl Description {
    pub fn sentence(&self) -> String {
        match self {
            Description::Fraction {
                numerator,
                denominator,
                edge,
                from,
            } => format!(
                "It meets {}, {} of the way along it from {}.",
                edge.name(),
                fraction_words(*numerator, *denominator),
                from.name()
            ),
        }
    }
}

fn fraction_words(numerator: u32, denominator: u32) -> String {
    const NUMBERS: [&str; 16] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
        "eleven", "twelve", "thirteen", "fourteen", "fifteen",
    ];
    let number = NUMBERS.get(numerator as usize).copied().unwrap_or("many");
    let plural = numerator > 1;
    let word = match (denominator, plural) {
        (2, false) => "half",
        (2, true) => "halves",
        (3, false) => "third",
        (3, true) => "thirds",
        (4, false) => "quarter",
        (4, true) => "quarters",
        (5, false) => "fifth",
        (5, true) => "fifths",
        (6, false) => "sixth",
        (6, true) => "sixths",
        (7, false) => "seventh",
        (7, true) => "sevenths",
        (8, false) => "eighth",
        (8, true) => "eighths",
        (9, false) => "ninth",
        (9, true) => "ninths",
        (10, false) => "tenth",
        (10, true) => "tenths",
        (12, false) => "twelfth",
        (12, true) => "twelfths",
        (16, false) => "sixteenth",
        _ => "sixteenths",
    };
    format!("{number} {word}")
}

/// What a step is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// A line the pattern needs.
    Target,
    /// A helper crease made so a later step can be found. It stays in the
    /// instructions.
    Helper,
}

/// How much of its line a step creases.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Made {
    Whole,
    /// Short pinches at the places the crease is wanted.
    Pinches {
        spans: Vec<Segment>,
    },
}

/// Which face of the paper is up for the fold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaperSide {
    Front,
    Back,
}

/// One crease made on the flat sheet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreasingStep {
    pub id: StepId,
    pub role: Role,
    /// The line the step creases, in the sheet frame (the unit frame, longer
    /// side 1). For a fold by eye this is the target picture.
    pub line: Line,
    pub segment: Segment,
    pub made: Made,
    pub how: How,
    pub side: PaperSide,
    /// What the caller asked for that this step makes, by the caller's tags.
    pub for_lines: Vec<u32>,
    /// What the construction found, in words that may use a fraction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<Description>,
    /// Marks this step is sighted from that are not on the paper when it is
    /// made, so the step as worded cannot be followed there. Empty when every
    /// mark it names can be found.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unfindable_marks: Vec<Point>,
}

impl CreasingStep {
    pub fn accuracy(&self) -> Accuracy {
        self.how.accuracy()
    }

    /// Every sentence the step shows, for the wording check.
    pub fn check_wording(&self) -> Result<(), WordingError> {
        if let Some(sentence) = self.how.sentence() {
            wording::check_instruction(&sentence)?;
        }
        if let Some(label) = self.accuracy().label() {
            wording::check_label(&label)?;
        }
        if let Some(description) = &self.description {
            wording::check_description(&description.sentence())?;
        }
        Ok(())
    }
}

/// A lettered point, and how the folder finds it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    pub letter: PointLetter,
    pub at: Point,
    /// The exact lines through it: edges and creases, at least two.
    pub through: Vec<Part>,
    /// The step whose pinch puts the mark on the paper, when one does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pinched_by: Option<StepId>,
}

/// A reference to a step that is exact. Only [`PlanBuilder`] makes one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExactRef(StepId);

impl ExactRef {
    pub fn step(self) -> StepId {
        self.0
    }
}

/// A part that is exact to cite: an edge, a corner, a crease an exact step
/// made, or a mark two such lines cross at. Only [`PlanBuilder`] makes one.
#[derive(Debug, Clone, PartialEq)]
pub struct ExactPart(Part);

impl ExactPart {
    pub fn part(&self) -> &Part {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum CreasingError {
    #[error("step {step}: {reason}")]
    Step { step: u32, reason: String },
    #[error("mark {letter}: {reason}")]
    Mark { letter: String, reason: String },
    #[error("step {step}: {error}")]
    Wording { step: u32, error: WordingError },
}

fn step_error(step: StepId, reason: impl Into<String>) -> CreasingError {
    CreasingError::Step {
        step: step.0,
        reason: reason.into(),
    }
}

/// The creases made on the flat sheet, in the order they are made. Read from
/// JSON only through [`CreasingPlan::validate`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "PlanWire")]
pub struct CreasingPlan {
    sheet: Sheet,
    steps: Vec<CreasingStep>,
    marks: Vec<Mark>,
    /// Requested lines that are an edge of the paper already.
    free: Vec<u32>,
    /// Requested lines that miss the paper.
    off_sheet: Vec<u32>,
}

#[derive(Deserialize)]
struct PlanWire {
    sheet: Sheet,
    steps: Vec<CreasingStep>,
    marks: Vec<Mark>,
    #[serde(default)]
    free: Vec<u32>,
    #[serde(default)]
    off_sheet: Vec<u32>,
}

impl TryFrom<PlanWire> for CreasingPlan {
    type Error = CreasingError;

    fn try_from(wire: PlanWire) -> Result<CreasingPlan, CreasingError> {
        let plan = CreasingPlan {
            sheet: wire.sheet,
            steps: wire.steps,
            marks: wire.marks,
            free: wire.free,
            off_sheet: wire.off_sheet,
        };
        plan.validate()?;
        Ok(plan)
    }
}

/// How many steps carry each label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counts {
    pub exact: usize,
    pub approximate: usize,
    pub by_eye: usize,
}

impl CreasingPlan {
    pub fn sheet(&self) -> &Sheet {
        &self.sheet
    }

    pub fn steps(&self) -> &[CreasingStep] {
        &self.steps
    }

    pub fn marks(&self) -> &[Mark] {
        &self.marks
    }

    pub fn free(&self) -> &[u32] {
        &self.free
    }

    pub fn off_sheet(&self) -> &[u32] {
        &self.off_sheet
    }

    pub fn step(&self, id: StepId) -> Option<&CreasingStep> {
        self.steps.get(id.0.checked_sub(1)? as usize)
    }

    /// The step that makes the caller's line `tag`.
    pub fn step_for(&self, tag: u32) -> Option<&CreasingStep> {
        self.steps
            .iter()
            .find(|s| s.role == Role::Target && s.for_lines.contains(&tag))
    }

    pub fn counts(&self) -> Counts {
        let mut counts = Counts::default();
        for step in &self.steps {
            if step.role == Role::Helper {
                continue;
            }
            match step.accuracy() {
                Accuracy::Exact => counts.exact += 1,
                Accuracy::Approximate { .. } => counts.approximate += 1,
                Accuracy::ByEye => counts.by_eye += 1,
            }
        }
        counts
    }

    /// The marks a step introduces that a later step uses: where its crease
    /// crosses the lines that were already there.
    fn introduced(&self, step: &CreasingStep) -> Vec<&Mark> {
        let used = |letter: PointLetter| {
            self.steps[step.id.0 as usize..]
                .iter()
                .any(|later| match &later.how {
                    How::Exact { construction } | How::Approximate { construction, .. } => {
                        construction.inputs().iter().any(
                            |part| matches!(part, Part::Point { letter: l, .. } if *l == letter),
                        )
                    }
                    _ => false,
                })
        };
        let made_by = |part: &Part| match part {
            Part::Crease { made_by, .. } => *made_by,
            _ => None,
        };
        self.marks
            .iter()
            .filter(|mark| {
                let latest = mark.through.iter().filter_map(made_by).max();
                latest == Some(step.id) && used(mark.letter)
            })
            .collect()
    }

    /// The step as the instructions word it: the construction, how much of the
    /// crease to make, and the points it puts on the paper that later steps
    /// use. None for a fold by eye, which shows its target instead.
    pub fn instruction(&self, id: StepId) -> Option<String> {
        let step = self.step(id)?;
        let base = step.how.sentence()?;
        let base = base.trim_end_matches('.');
        let marks = self.introduced(step);
        let meets = |mark: &Mark| {
            mark.through
                .iter()
                .find(
                    |part| !matches!(part, Part::Crease { made_by: Some(m), .. } if *m == step.id),
                )
                .map_or_else(|| "another crease".to_string(), Part::name)
        };
        let mut text = match &step.made {
            Made::Whole => match (
                has_mirror_roots(&step.how),
                end_name(&self.sheet, step.segment[0]),
                end_name(&self.sheet, step.segment[1]),
            ) {
                (true, Some(from), Some(to)) => {
                    format!("{base}, so the crease runs from {from} to {to}.")
                }
                _ => format!("{base}."),
            },
            Made::Pinches { .. } if marks.is_empty() => {
                format!("{base}, creasing only a short pinch.")
            }
            Made::Pinches { .. } => format!(
                "{base}, creasing only a short pinch where it meets {}.",
                meets(marks[0])
            ),
        };
        for (index, mark) in marks.iter().enumerate() {
            let place = match (&step.made, index) {
                (Made::Pinches { .. }, 0) => "Call that point".to_string(),
                _ => format!("Call the point where it meets {} point", meets(mark)),
            };
            text.push_str(&format!(" {place} {}.", mark.letter.name()));
        }
        Some(text)
    }

    /// Whether every step can be followed as worded: no step is sighted from a
    /// mark that is not on the paper.
    pub fn is_followable(&self) -> bool {
        self.steps.iter().all(|s| s.unfindable_marks.is_empty())
    }

    /// Re-check every claim the plan makes: each step exact only if it cites
    /// exact references and the construction lands on its line, each
    /// approximate error true, each mark found by exact lines, every sentence
    /// in the allowed words.
    pub fn validate(&self) -> Result<(), CreasingError> {
        for (index, step) in self.steps.iter().enumerate() {
            let before = Before {
                sheet: &self.sheet,
                steps: &self.steps[..index],
                marks: &self.marks,
            };
            before.check(step)?;
            step.check_wording()
                .map_err(|error| CreasingError::Wording {
                    step: step.id.0,
                    error,
                })?;
            if let Some(text) = self.instruction(step.id) {
                wording::check_instruction(&text).map_err(|error| CreasingError::Wording {
                    step: step.id.0,
                    error,
                })?;
            }
        }
        for mark in &self.marks {
            let before = Before {
                sheet: &self.sheet,
                steps: &self.steps,
                marks: &self.marks,
            };
            before.check_mark(mark)?;
        }
        Ok(())
    }
}

/// The plan as it stands before one step: what that step may cite.
struct Before<'p> {
    sheet: &'p Sheet,
    steps: &'p [CreasingStep],
    marks: &'p [Mark],
}

impl Before<'_> {
    fn check(&self, step: &CreasingStep) -> Result<(), CreasingError> {
        let expected = StepId(self.steps.len() as u32 + 1);
        if step.id != expected {
            return Err(step_error(
                step.id,
                format!("expected step number {}", expected.0),
            ));
        }
        match &step.how {
            How::ByEye => Ok(()),
            How::Press { along } => {
                self.check_exact_part(step.id, along)?;
                match along.line() {
                    Some(line) if line.approx_eq(&step.line) => Ok(()),
                    _ => Err(step_error(
                        step.id,
                        "a press is along the crease it repeats",
                    )),
                }
            }
            How::Exact { construction } => {
                self.check_exact_inputs(step.id, construction)?;
                match landed(self.sheet, construction, &step.line) {
                    Some(error) if error <= TOL => Ok(()),
                    Some(error) => Err(step_error(
                        step.id,
                        format!("labelled exact, but the construction lands {error:e} off"),
                    )),
                    None => Err(step_error(step.id, "the construction yields no fold")),
                }
            }
            How::Approximate {
                construction,
                error_percent,
            } => {
                self.check_exact_inputs(step.id, construction)?;
                let Some(made) = nearest(self.sheet, construction, &step.line) else {
                    return Err(step_error(step.id, "the construction yields no fold"));
                };
                let true_error = error_percent_of(self.sheet, &step.line, &made);
                if (true_error - error_percent).abs() > 1e-6 {
                    return Err(step_error(
                        step.id,
                        format!("states an error of {error_percent}%, but it is {true_error}%"),
                    ));
                }
                Ok(())
            }
        }
    }

    fn check_exact_inputs(
        &self,
        step: StepId,
        construction: &Construction,
    ) -> Result<(), CreasingError> {
        construction
            .inputs()
            .iter()
            .try_for_each(|part| self.check_exact_part(step, part))
    }

    fn check_exact_part(&self, step: StepId, part: &Part) -> Result<(), CreasingError> {
        let refuse = |why: &str| Err(step_error(step, why));
        match part {
            Part::Edge { segment, .. } => match Line::from_points(segment[0], segment[1]) {
                Some(line) if self.sheet.edge_of(&line).is_some() => Ok(()),
                _ => refuse("cites an edge that is not an edge of the paper"),
            },
            Part::Corner { at, .. } => match self.sheet.corner_of(*at) {
                Some(_) => Ok(()),
                None => refuse("cites a corner that is not a corner of the paper"),
            },
            Part::Crease { made_by, segment } => {
                let Some(made_by) = made_by else {
                    return refuse("cites a crease with no step that made it");
                };
                let Some(made) = made_by
                    .0
                    .checked_sub(1)
                    .and_then(|i| self.steps.get(i as usize))
                else {
                    return refuse("cites a crease no earlier step made");
                };
                if !made.how.is_exact() {
                    return refuse("cites a crease that is not exact");
                }
                let same = Line::from_points(segment[0], segment[1])
                    .is_some_and(|line| line.approx_eq(&made.line));
                if same {
                    Ok(())
                } else {
                    refuse("cites a crease that is not on the line the step made")
                }
            }
            Part::Point { letter, at } => {
                let Some(mark) = self.marks.iter().find(|m| m.letter == *letter) else {
                    return refuse("cites a point with no mark");
                };
                if distance(mark.at, *at) > TOL {
                    return refuse("cites a point away from its mark");
                }
                if !self.mark_is_found(step, mark) {
                    return refuse("cites a mark that two exact lines do not find");
                }
                Ok(())
            }
            Part::Flap { .. } => refuse("cites a flap in a flat plan"),
        }
    }

    /// Whether two distinct exact lines, made before `step`, pass through the
    /// mark.
    fn mark_is_found(&self, step: StepId, mark: &Mark) -> bool {
        let mut lines: Vec<Line> = Vec::new();
        for part in &mark.through {
            let found = part.is_line()
                && self.check_exact_part(step, part).is_ok()
                && part
                    .line()
                    .is_some_and(|line| line.distance_to_point(mark.at) <= 10.0 * TOL);
            if !found {
                return false;
            }
            if let Some(line) = part.line()
                && !lines.iter().any(|l| l.approx_eq(&line))
            {
                lines.push(line);
            }
        }
        lines.len() >= 2
    }

    fn check_mark(&self, mark: &Mark) -> Result<(), CreasingError> {
        let after_all = StepId(self.steps.len() as u32 + 1);
        if self.mark_is_found(after_all, mark) {
            Ok(())
        } else {
            Err(CreasingError::Mark {
                letter: mark.letter.name(),
                reason: "two exact lines do not find it".to_string(),
            })
        }
    }
}

/// Whether the construction can make more than one crease (axioms 3, 5 and
/// 6), so its sentence alone does not say which: the kabuto's two diagonals
/// from the middle of an edge are each that edge folded onto the centre crease.
fn has_mirror_roots(how: &How) -> bool {
    match how {
        How::Exact { construction } | How::Approximate { construction, .. } => {
            matches!(construction.axiom(), 3 | 5 | 6)
        }
        How::Press { .. } | How::ByEye => false,
    }
}

/// How a sentence names where a crease reaches the edge of the paper: the
/// corner it runs into, or the edge it meets.
fn end_name(sheet: &Sheet, at: Point) -> Option<String> {
    if let Some(corner) = sheet.corner_of(at) {
        return Some(format!("the {} corner", corner_words(corner)));
    }
    let side = if at[0].abs() <= TOL {
        EdgeSide::Left
    } else if (at[0] - sheet.width).abs() <= TOL {
        EdgeSide::Right
    } else if at[1].abs() <= TOL {
        EdgeSide::Bottom
    } else if (at[1] - sheet.height).abs() <= TOL {
        EdgeSide::Top
    } else {
        return None;
    };
    Some(format!("the {} edge", side_word(side)))
}

fn distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// How far the construction's nearest fold lands from `target`; none when it
/// yields no fold.
fn landed(sheet: &Sheet, construction: &Construction, target: &Line) -> Option<f64> {
    nearest(sheet, construction, target).map(|line| line_residual(&line, target))
}

/// The fold of the construction nearest `target`.
pub(crate) fn nearest(sheet: &Sheet, construction: &Construction, target: &Line) -> Option<Line> {
    construction
        .geometry()?
        .nearest_root(sheet, target)
        .map(|certificate| certificate.line)
}

/// How far `made` lands from `target` over the paper, as a percentage of the
/// paper's longer side: the largest gap at the ends of either line's run on the
/// paper.
pub(crate) fn error_percent_of(sheet: &Sheet, target: &Line, made: &Line) -> f64 {
    let side = sheet.width.max(sheet.height);
    let mut worst: f64 = 0.0;
    for (line, other) in [(target, made), (made, target)] {
        if let Some((a, b)) = sheet.clip(line) {
            worst = worst
                .max(other.distance_to_point(a))
                .max(other.distance_to_point(b));
        }
    }
    worst / side * 100.0
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum BuildError {
    #[error("not a step of this plan")]
    UnknownStep,
    #[error("a mark needs two distinct exact lines through it")]
    MarkNeedsTwoLines,
    #[error("the point is not on the paper")]
    OffPaper,
    #[error("{0}")]
    Refused(CreasingError),
    #[error(transparent)]
    Construction(#[from] ConstructionError),
}

/// What a step needs besides how it is made.
#[derive(Debug, Clone)]
pub struct StepSpec {
    pub role: Role,
    pub line: Line,
    pub segment: Segment,
    pub made: Made,
    pub side: PaperSide,
    pub for_lines: Vec<u32>,
    pub unfindable_marks: Vec<Point>,
}

/// Builds a [`CreasingPlan`], refusing a step that claims more than it shows.
#[derive(Debug, Clone)]
pub struct PlanBuilder {
    plan: CreasingPlan,
    lettering: Lettering,
}

impl PlanBuilder {
    pub fn new(sheet: Sheet) -> PlanBuilder {
        PlanBuilder {
            plan: CreasingPlan {
                sheet,
                steps: Vec::new(),
                marks: Vec::new(),
                free: Vec::new(),
                off_sheet: Vec::new(),
            },
            lettering: Lettering::new(),
        }
    }

    pub fn sheet(&self) -> &Sheet {
        &self.plan.sheet
    }

    pub fn steps(&self) -> &[CreasingStep] {
        &self.plan.steps
    }

    pub fn note_free(&mut self, tag: u32) {
        self.plan.free.push(tag);
    }

    pub fn note_off_sheet(&mut self, tag: u32) {
        self.plan.off_sheet.push(tag);
    }

    /// The paper's edge on `side`.
    pub fn edge(&self, side: EdgeSide) -> ExactPart {
        let sheet = &self.plan.sheet;
        let [a, b, c, d] = sheet.corners();
        let segment = match side {
            EdgeSide::Left => [a, c],
            EdgeSide::Right => [b, d],
            EdgeSide::Bottom => [a, b],
            EdgeSide::Top => [c, d],
        };
        ExactPart(Part::Edge {
            side: Some(side),
            segment,
        })
    }

    /// The paper's corner `name`.
    pub fn corner(&self, name: CornerName) -> ExactPart {
        let index = Sheet::CORNER_NAMES.iter().position(|c| *c == name);
        let at = self.plan.sheet.corners()[index.unwrap_or(0)];
        ExactPart(Part::Corner {
            corner: Some(name),
            at,
        })
    }

    /// The crease an exact step made.
    pub fn crease(&self, step: ExactRef) -> Result<ExactPart, BuildError> {
        let made = self.plan.step(step.0).ok_or(BuildError::UnknownStep)?;
        if !made.how.is_exact() {
            return Err(BuildError::UnknownStep);
        }
        Ok(ExactPart(Part::Crease {
            made_by: Some(made.id),
            segment: made.segment,
        }))
    }

    /// The reference for a step that is exact, or none.
    pub fn exact_ref(&self, step: StepId) -> Option<ExactRef> {
        self.plan
            .step(step)
            .filter(|s| s.how.is_exact())
            .map(|s| ExactRef(s.id))
    }

    /// The lettered point where exact lines cross.
    pub fn mark(&mut self, at: Point, through: &[ExactPart]) -> Result<ExactPart, BuildError> {
        if !self.plan.sheet.contains(at, TOL) {
            return Err(BuildError::OffPaper);
        }
        let lines: Vec<&Part> = through
            .iter()
            .map(ExactPart::part)
            .filter(|p| p.is_line())
            .collect();
        let mut distinct: Vec<Line> = Vec::new();
        for line in lines.iter().filter_map(|p| p.line()) {
            if line.distance_to_point(at) > 10.0 * TOL {
                return Err(BuildError::MarkNeedsTwoLines);
            }
            if !distinct.iter().any(|l| l.approx_eq(&line)) {
                distinct.push(line);
            }
        }
        if distinct.len() < 2 {
            return Err(BuildError::MarkNeedsTwoLines);
        }
        let letter = self.lettering.letter_for(at);
        if !self.plan.marks.iter().any(|m| m.letter == letter) {
            let pinched_by = lines.iter().find_map(|part| match part {
                Part::Crease {
                    made_by: Some(id), ..
                } => self
                    .plan
                    .step(*id)
                    .filter(|s| matches!(&s.made, Made::Pinches { spans } if spans.iter().any(|span| near_segment(at, *span))))
                    .map(|s| s.id),
                _ => None,
            });
            self.plan.marks.push(Mark {
                letter,
                at,
                through: lines.into_iter().cloned().collect(),
                pinched_by,
            });
        }
        Ok(ExactPart(Part::Point { letter, at }))
    }

    /// An exact step: `inputs` in the axiom's slot order.
    pub fn push_exact(
        &mut self,
        spec: StepSpec,
        axiom: u8,
        root: u8,
        inputs: Vec<ExactPart>,
    ) -> Result<ExactRef, BuildError> {
        let construction =
            Construction::new(axiom, inputs.into_iter().map(|p| p.0).collect(), root)?;
        let id = self.push(spec, |_| How::Exact { construction })?;
        Ok(ExactRef(id))
    }

    /// A press along the crease an exact step made.
    pub fn push_press(&mut self, spec: StepSpec, along: ExactRef) -> Result<ExactRef, BuildError> {
        let along = self.crease(along)?.0;
        let id = self.push(spec, |_| How::Press { along })?;
        Ok(ExactRef(id))
    }

    /// The closest construction found. It returns no reference: nothing may
    /// cite an approximate step.
    pub fn push_approximate(
        &mut self,
        spec: StepSpec,
        axiom: u8,
        root: u8,
        inputs: Vec<ExactPart>,
    ) -> Result<(), BuildError> {
        let construction =
            Construction::new(axiom, inputs.into_iter().map(|p| p.0).collect(), root)?;
        let made = nearest(&self.plan.sheet, &construction, &spec.line).ok_or(
            BuildError::Refused(step_error(
                StepId(self.plan.steps.len() as u32 + 1),
                "the construction yields no fold",
            )),
        )?;
        let error_percent = error_percent_of(&self.plan.sheet, &spec.line, &made);
        self.push(spec, |_| How::Approximate {
            construction,
            error_percent,
        })?;
        Ok(())
    }

    /// A fold by eye: the step's line is the picture.
    pub fn push_by_eye(&mut self, spec: StepSpec) -> Result<(), BuildError> {
        self.push(spec, |_| How::ByEye)?;
        Ok(())
    }

    fn push(
        &mut self,
        spec: StepSpec,
        how: impl FnOnce(StepId) -> How,
    ) -> Result<StepId, BuildError> {
        let id = StepId(self.plan.steps.len() as u32 + 1);
        let how = how(id);
        let description = match (&how, spec.role) {
            (How::Exact { .. }, Role::Target) => describe(&self.plan.sheet, &spec.line),
            _ => None,
        };
        let step = CreasingStep {
            id,
            role: spec.role,
            line: spec.line,
            segment: spec.segment,
            made: spec.made,
            how,
            side: spec.side,
            for_lines: spec.for_lines,
            description,
            unfindable_marks: spec.unfindable_marks,
        };
        Before {
            sheet: &self.plan.sheet,
            steps: &self.plan.steps,
            marks: &self.plan.marks,
        }
        .check(&step)
        .map_err(BuildError::Refused)?;
        step.check_wording()
            .map_err(|error| BuildError::Refused(CreasingError::Wording { step: id.0, error }))?;
        self.plan.steps.push(step);
        Ok(id)
    }

    /// The plan, after a last check of every claim in it.
    pub fn finish(self) -> Result<CreasingPlan, CreasingError> {
        self.plan.validate()?;
        Ok(self.plan)
    }
}

fn near_segment(p: Point, segment: Segment) -> bool {
    let [a, b] = segment;
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length2 = dx * dx + dy * dy;
    let t = if length2 <= 0.0 {
        0.0
    } else {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length2).clamp(0.0, 1.0)
    };
    distance(p, [a[0] + t * dx, a[1] + t * dy]) <= 1e-6
}

/// Where `line` meets an edge of the paper, as a simple fraction of the way
/// from the nearer corner: the description that follows the construction.
fn describe(sheet: &Sheet, line: &Line) -> Option<Description> {
    let edges = sheet.edges();
    let [sw, se, nw, ne] = sheet.corners();
    let names = Sheet::CORNER_NAMES;
    // Edge order: bottom, top, left, right, each with its two ends.
    let table = [
        (EdgeSide::Bottom, 2, sw, se, names[0], names[1]),
        (EdgeSide::Top, 3, nw, ne, names[2], names[3]),
        (EdgeSide::Left, 0, sw, nw, names[0], names[2]),
        (EdgeSide::Right, 1, se, ne, names[1], names[3]),
    ];
    let mut best: Option<(u32, Description)> = None;
    for (side, index, start, end, start_name, end_name) in table {
        let Some(at) = line.intersect(&edges[index]) else {
            continue;
        };
        let length = distance(start, end);
        let along = distance(start, at) / length;
        let on_edge = (distance(start, at) + distance(at, end) - length).abs() <= TOL;
        if !on_edge || along <= TOL || along >= 1.0 - TOL {
            continue;
        }
        let (from, from_name, share) = if along <= 0.5 {
            (start, start_name, along)
        } else {
            (end, end_name, 1.0 - along)
        };
        let Some((numerator, denominator)) = simple_fraction(share) else {
            continue;
        };
        if best.as_ref().is_none_or(|(d, _)| denominator < *d) {
            best = Some((
                denominator,
                Description::Fraction {
                    numerator,
                    denominator,
                    edge: Part::Edge {
                        side: Some(side),
                        segment: [start, end],
                    },
                    from: Part::Corner {
                        corner: Some(from_name),
                        at: from,
                    },
                },
            ));
        }
    }
    best.map(|(_, description)| description)
}

const FRACTION_DENOMINATORS: [u32; 11] = [2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 16];

fn simple_fraction(share: f64) -> Option<(u32, u32)> {
    FRACTION_DENOMINATORS.into_iter().find_map(|denominator| {
        let scaled = share * f64::from(denominator);
        let numerator = scaled.round();
        let fits = numerator >= 1.0 && (scaled - numerator).abs() <= 1e-9;
        let numerator = numerator as u32;
        (fits && gcd(numerator, denominator) == 1 && numerator < 16)
            .then_some((numerator, denominator))
    })
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}
