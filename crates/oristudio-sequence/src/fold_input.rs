//! `.fold` JSON to the engine's [`CreasePatternInput`].
//!
//! The engine takes plain segments, not files, so this is the one place a FOLD
//! file's letters get a meaning: `B` border, `M` mountain, `V` valley, and
//! `F`, `C`, `J` auxiliary lines (flat, cut and join edges are not folded in
//! the finished form). `U` is refused: the owner assigns an unassigned crease
//! before sequencing (spec 7.4), and guessing its letter would invent a
//! pattern.
//!
//! The `F` lines are also kept apart, as [`FoldPattern::flat_lines`]: the
//! finished form does not fold them, but they say the design has those
//! creases, which the final proof allows a plan to leave (plan decision 31).

use oristudio_fold::anchor::SheetSegment;
use oristudio_fold::{CreasePatternInput, ImportKind, ImportSegment, ImportSpace};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// How many edges carry each FOLD assignment letter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AssignmentCounts {
    pub border: usize,
    pub mountain: usize,
    pub valley: usize,
    pub flat: usize,
    pub cut: usize,
    pub join: usize,
    pub unassigned: usize,
}

impl AssignmentCounts {
    pub fn edges(&self) -> usize {
        self.border
            + self.mountain
            + self.valley
            + self.flat
            + self.cut
            + self.join
            + self.unassigned
    }

    /// Mountains and valleys: the creases the finished form folds.
    pub fn folded(&self) -> usize {
        self.mountain + self.valley
    }

    /// Flat, cut and join edges, which the import keeps only as guides.
    pub fn auxiliary(&self) -> usize {
        self.flat + self.cut + self.join
    }

    fn count(&mut self, letter: Letter) {
        match letter {
            Letter::Border => self.border += 1,
            Letter::Mountain => self.mountain += 1,
            Letter::Valley => self.valley += 1,
            Letter::Flat => self.flat += 1,
            Letter::Cut => self.cut += 1,
            Letter::Join => self.join += 1,
            Letter::Unassigned => self.unassigned += 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Letter {
    Border,
    Mountain,
    Valley,
    Flat,
    Cut,
    Join,
    Unassigned,
}

impl Letter {
    fn of(text: &str) -> Option<Letter> {
        Some(match text {
            "B" => Letter::Border,
            "M" => Letter::Mountain,
            "V" => Letter::Valley,
            "F" => Letter::Flat,
            "C" => Letter::Cut,
            "J" => Letter::Join,
            "U" => Letter::Unassigned,
            _ => return None,
        })
    }
}

/// A FOLD crease pattern read for the engine.
#[derive(Debug, Clone, PartialEq)]
pub struct FoldPattern {
    pub input: CreasePatternInput,
    pub counts: AssignmentCounts,
    /// The `F` edges, by their sheet ends.
    pub flat_lines: Vec<SheetSegment>,
    /// SHA-256 of the input's JSON: what two files that mean the same
    /// pattern share, whatever else the file carries.
    pub hash: String,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum FoldReadError {
    #[error("not JSON: {0}")]
    Json(String),
    #[error("the file has no `{0}`")]
    Missing(&'static str),
    #[error("`{field}` is malformed: {reason}")]
    Malformed { field: &'static str, reason: String },
    #[error("edge {edge} has the assignment {found:?}, which is not a FOLD letter")]
    UnknownAssignment { edge: usize, found: String },
    #[error(
        "{} edges are unassigned (U): assign each crease a mountain or valley before sequencing",
        counts.unassigned
    )]
    Unassigned { counts: AssignmentCounts },
}

impl FoldReadError {
    pub fn code(&self) -> &'static str {
        match self {
            FoldReadError::Json(_) => "fold_not_json",
            FoldReadError::Missing(_) => "fold_missing_field",
            FoldReadError::Malformed { .. } => "fold_malformed",
            FoldReadError::UnknownAssignment { .. } => "fold_unknown_assignment",
            FoldReadError::Unassigned { .. } => "fold_unassigned_crease",
        }
    }

    /// The letter counts, when the file was read far enough to have them.
    pub fn counts(&self) -> Option<AssignmentCounts> {
        match self {
            FoldReadError::Unassigned { counts } => Some(*counts),
            _ => None,
        }
    }
}

pub fn read_fold(text: &str) -> Result<FoldPattern, FoldReadError> {
    let document: Value =
        serde_json::from_str(text).map_err(|error| FoldReadError::Json(error.to_string()))?;
    read_fold_value(&document)
}

pub fn read_fold_value(document: &Value) -> Result<FoldPattern, FoldReadError> {
    let coords = field(document, "vertices_coords")?
        .iter()
        .map(point)
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| malformed("vertices_coords", "a vertex is not two finite numbers"))?;
    let edges = field(document, "edges_vertices")?
        .iter()
        .map(pair)
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| malformed("edges_vertices", "an edge is not two vertex indices"))?;
    let assignments = field(document, "edges_assignment")?;
    if assignments.len() != edges.len() {
        return Err(malformed(
            "edges_assignment",
            format!(
                "{} assignments for {} edges",
                assignments.len(),
                edges.len()
            ),
        ));
    }

    let mut counts = AssignmentCounts::default();
    let mut segments = Vec::with_capacity(edges.len());
    let mut flat_lines = Vec::new();
    for (edge, (ends, assignment)) in edges.iter().zip(assignments).enumerate() {
        let text = assignment
            .as_str()
            .ok_or_else(|| malformed("edges_assignment", "an assignment is not a string"))?;
        let letter = Letter::of(text).ok_or_else(|| FoldReadError::UnknownAssignment {
            edge,
            found: text.to_string(),
        })?;
        counts.count(letter);
        let kind = match letter {
            Letter::Border => ImportKind::Border,
            Letter::Mountain => ImportKind::Mountain,
            Letter::Valley => ImportKind::Valley,
            Letter::Flat | Letter::Cut | Letter::Join => ImportKind::Aux,
            Letter::Unassigned => continue,
        };
        let vertex = |index: usize| {
            coords
                .get(index)
                .copied()
                .ok_or_else(|| malformed("edges_vertices", format!("no vertex {index}")))
        };
        let (from, to) = (vertex(ends[0])?, vertex(ends[1])?);
        if letter == Letter::Flat {
            flat_lines.push(SheetSegment::new(from, to));
        }
        segments.push(ImportSegment { from, to, kind });
    }
    if counts.unassigned > 0 {
        return Err(FoldReadError::Unassigned { counts });
    }

    let input = CreasePatternInput {
        space: ImportSpace::Sheet,
        segments,
    };
    let hash = hash_input(&input)?;
    Ok(FoldPattern {
        input,
        counts,
        flat_lines,
        hash,
    })
}

fn hash_input(input: &CreasePatternInput) -> Result<String, FoldReadError> {
    let json = serde_json::to_string(input)
        .map_err(|error| malformed("vertices_coords", error.to_string()))?;
    Ok(hex(&Sha256::digest(json.as_bytes())))
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn field<'a>(document: &'a Value, name: &'static str) -> Result<&'a Vec<Value>, FoldReadError> {
    match document.get(name) {
        None => Err(FoldReadError::Missing(name)),
        Some(value) => value
            .as_array()
            .ok_or_else(|| malformed(name, "not an array")),
    }
}

fn malformed(field: &'static str, reason: impl Into<String>) -> FoldReadError {
    FoldReadError::Malformed {
        field,
        reason: reason.into(),
    }
}

fn point(value: &Value) -> Option<[f64; 2]> {
    let numbers = value.as_array()?;
    let x = numbers.first()?.as_f64()?;
    let y = numbers.get(1)?.as_f64()?;
    (x.is_finite() && y.is_finite()).then_some([x, y])
}

fn pair(value: &Value) -> Option<[usize; 2]> {
    let ends = value.as_array()?;
    if ends.len() != 2 {
        return None;
    }
    Some([
        usize::try_from(ends[0].as_u64()?).ok()?,
        usize::try_from(ends[1].as_u64()?).ok()?,
    ])
}
