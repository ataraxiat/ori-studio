//! The benchmark sets (spec 4), without touching a disk.
//!
//! The designs are Flat-Folder's examples, outside the repository
//! (`CP_INSTRUCTIONS_CORPUS` names the `examples` directory). This module
//! holds what is known about them by name: which file is which benchmark,
//! which six are held out, what Flat-Folder published about each. Reading
//! files is [`crate::corpus_fs`].

use std::path::Path;

use serde::{Deserialize, Serialize};

/// The variable that names Flat-Folder's `examples` directory.
pub const CORPUS_VARIABLE: &str = "CP_INSTRUCTIONS_CORPUS";

/// The folder of Flat-Folder's examples that the benchmarks and the held-out
/// set come from.
pub const INSTAGRAM_DIR: &str = "instagram";

/// The held-out set's file numbers (spec 4). Nobody looks at their results
/// before the first decision run.
pub const HELD_OUT_NUMBERS: [&str; 6] = ["001", "038", "045", "052", "073", "113"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Benchmark {
    Kabuto,
    Crane,
    FrogLily,
    Modern,
}

/// Where a benchmark's crease pattern is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BenchmarkSource {
    /// A file of the corpus, by its number.
    Corpus {
        number: &'static str,
        /// A committed copy for when the corpus is absent.
        fallback: Option<&'static str>,
    },
    /// A committed fixture, relative to the repository root.
    Fixture(&'static str),
}

impl Benchmark {
    pub const ALL: [Benchmark; 4] = [
        Benchmark::Kabuto,
        Benchmark::Crane,
        Benchmark::FrogLily,
        Benchmark::Modern,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Benchmark::Kabuto => "kabuto",
            Benchmark::Crane => "crane",
            Benchmark::FrogLily => "frog-lily",
            Benchmark::Modern => "modern",
        }
    }

    pub fn from_name(name: &str) -> Option<Benchmark> {
        Benchmark::ALL.into_iter().find(|b| b.name() == name)
    }

    pub fn source(self) -> BenchmarkSource {
        match self {
            Benchmark::Kabuto => BenchmarkSource::Corpus {
                number: "002",
                fallback: Some("tests/fixtures/flat-folder/kabuto.fold"),
            },
            Benchmark::Crane => BenchmarkSource::Corpus {
                number: "004",
                fallback: None,
            },
            // Spec 8.3 "Replacing modern": 227 (Komatsu, Rabbit) had no proven
            // named move at its finished state in any tried order, so modern is
            // 232, the lowest number after 227 that qualifies (plan row 39).
            Benchmark::Modern => BenchmarkSource::Corpus {
                number: "232",
                fallback: None,
            },
            Benchmark::FrogLily => {
                BenchmarkSource::Fixture("tests/fixtures/cp-instructions/frog-lily.fold")
            }
        }
    }

    /// The order the engine produced while authoring the pattern, as its
    /// index among the orders of the import that reads `F` as hinted flat
    /// creases (plan decisions 16, 17 and 32). The harness finds it by its
    /// state, never by this index in its own import.
    pub fn authored_order(self) -> Option<usize> {
        match self {
            Benchmark::FrogLily => Some(5861),
            _ => None,
        }
    }

    /// The layer orders Flat-Folder published for the pattern, where the spec
    /// pins them.
    pub fn published_orders(self) -> Option<u64> {
        match self {
            Benchmark::Kabuto => Some(9),
            Benchmark::Crane => Some(5),
            Benchmark::Modern => Some(9216),
            Benchmark::FrogLily => None,
        }
    }
}

/// What a run asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetRequest {
    Benchmarks,
    Named(Vec<Benchmark>),
    HeldOut,
    /// Every `*.fold` under the corpus, less the held-out files unless the
    /// run is a decision run.
    Broad,
    Files(Vec<std::path::PathBuf>),
}

impl SetRequest {
    /// A short label for a directory name.
    pub fn label(&self) -> String {
        match self {
            SetRequest::Benchmarks => "benchmarks".to_string(),
            SetRequest::Named(names) => {
                names.iter().map(|b| b.name()).collect::<Vec<_>>().join("+")
            }
            SetRequest::HeldOut => "held-out".to_string(),
            SetRequest::Broad => "broad".to_string(),
            SetRequest::Files(_) => "files".to_string(),
        }
    }
}

/// Permission to read held-out results: the first decision run (spec 8.3).
///
/// There is one way to get one, [`DecisionRun::declare`], and it is a word in
/// the call. A run that never says it cannot resolve a held-out file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecisionRun(());

impl DecisionRun {
    pub fn declare() -> DecisionRun {
        DecisionRun(())
    }
}

/// Whether a path is one of the six held-out files: a numbered example in the
/// `instagram` folder.
pub fn is_held_out(path: &Path) -> bool {
    let in_instagram = path
        .parent()
        .and_then(Path::file_name)
        .is_some_and(|dir| dir == INSTAGRAM_DIR);
    let number = path
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.split('_').next());
    in_instagram && number.is_some_and(|n| HELD_OUT_NUMBERS.contains(&n))
}

/// The file number a corpus file name starts with (`002` of
/// `002_traditional_Kabuto.fold`).
pub fn file_number(path: &Path) -> Option<&str> {
    let stem = path.file_name()?.to_str()?;
    let number = stem.split('_').next()?;
    (!number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())).then_some(number)
}

/// A row of `instagram_data.csv`: what Flat-Folder published for a design.
///
/// The file has edge counts, not folded-crease counts; the folded creases of
/// a pattern are counted from its own file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Published {
    pub number: String,
    pub author: String,
    pub title: String,
    pub vertices: u64,
    pub edges: u64,
    pub faces: u64,
    /// Valid layer orders; `None` when the count is past `u64`, as some
    /// published ones are.
    pub states: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CsvError {
    #[error("the published table has no `{0}` column")]
    NoColumn(&'static str),
    #[error("line {line} of the published table: {reason}")]
    Row { line: usize, reason: String },
}

/// Parse `instagram_data.csv`. Its fields never contain commas or quotes.
pub fn parse_published(csv: &str) -> Result<Vec<Published>, CsvError> {
    let mut lines = csv.lines();
    let header: Vec<&str> = lines.next().unwrap_or("").split(',').collect();
    let column = |name: &'static str| {
        header
            .iter()
            .position(|h| *h == name)
            .ok_or(CsvError::NoColumn(name))
    };
    let (number, author, title) = (column("number")?, column("author")?, column("title")?);
    let (vertices, edges, faces, states) = (
        column("vertices")?,
        column("edges")?,
        column("faces")?,
        column("states")?,
    );
    let mut rows = Vec::new();
    for (at, line) in lines.enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        let line_number = at + 2;
        let fields: Vec<&str> = line.split(',').collect();
        let text = |i: usize| -> Result<&str, CsvError> {
            fields.get(i).copied().ok_or(CsvError::Row {
                line: line_number,
                reason: "too few fields".into(),
            })
        };
        let count = |i: usize| -> Result<u64, CsvError> {
            let field = text(i)?;
            field.trim().parse().map_err(|_| CsvError::Row {
                line: line_number,
                reason: format!("{field:?} is not a count"),
            })
        };
        rows.push(Published {
            number: text(number)?.to_string(),
            author: text(author)?.to_string(),
            title: text(title)?.to_string(),
            vertices: count(vertices)?,
            edges: count(edges)?,
            faces: count(faces)?,
            states: text(states)?.trim().parse().ok(),
        });
    }
    Ok(rows)
}
