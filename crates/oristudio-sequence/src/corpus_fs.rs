//! Resolving a set request against a directory (native only: the library
//! reads no files on `wasm32`).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::corpus::{
    Benchmark, BenchmarkSource, DecisionRun, HELD_OUT_NUMBERS, INSTAGRAM_DIR, Published,
    SetRequest, file_number, is_held_out, parse_published,
};

/// One crease pattern to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatternSource {
    pub name: String,
    pub path: PathBuf,
    pub published: Option<Published>,
}

/// A pattern that was asked for and could not be found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Missing {
    pub name: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Resolved {
    pub sources: Vec<PatternSource>,
    pub missing: Vec<Missing>,
}

#[derive(Debug, thiserror::Error)]
pub enum CorpusError {
    #[error(
        "the held-out set is not available before the first decision run: pass --decision-run to say this is one"
    )]
    HeldOutGuarded,
    #[error(
        "the corpus is not set: point CP_INSTRUCTIONS_CORPUS at Flat-Folder's examples directory"
    )]
    NoCorpus,
    #[error("{path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error(transparent)]
    Csv(#[from] crate::corpus::CsvError),
}

/// Flat-Folder's examples (when there are any) and the repository root, for
/// the committed fixtures.
#[derive(Debug, Clone)]
pub struct Corpus {
    examples: Option<PathBuf>,
    repo_root: PathBuf,
}

impl Corpus {
    pub fn new(examples: Option<PathBuf>, repo_root: PathBuf) -> Corpus {
        Corpus {
            examples,
            repo_root,
        }
    }

    pub fn examples(&self) -> Option<&Path> {
        self.examples.as_deref()
    }

    pub fn resolve(
        &self,
        request: &SetRequest,
        decision: Option<DecisionRun>,
    ) -> Result<Resolved, CorpusError> {
        let published = self.published()?;
        let source = |name: String, path: PathBuf| {
            let row = file_number(&path).and_then(|n| {
                published
                    .iter()
                    .find(|row| row.number == n && path.parent().is_some_and(in_instagram))
                    .cloned()
            });
            PatternSource {
                name,
                path,
                published: row,
            }
        };
        let mut out = Resolved::default();
        match request {
            SetRequest::Benchmarks => self.benchmarks(&Benchmark::ALL, &source, &mut out),
            SetRequest::Named(names) => self.benchmarks(names, &source, &mut out),
            SetRequest::HeldOut => {
                decision.ok_or(CorpusError::HeldOutGuarded)?;
                let dir = self.instagram()?;
                for number in HELD_OUT_NUMBERS {
                    match find_numbered(&dir, number)? {
                        Some(path) => out.sources.push(source(stem(&path), path)),
                        None => out.missing.push(Missing {
                            name: number.to_string(),
                            reason: format!("no file numbered {number} in {}", dir.display()),
                        }),
                    }
                }
            }
            SetRequest::Broad => {
                let root = self.examples.as_deref().ok_or(CorpusError::NoCorpus)?;
                for path in fold_files(root)? {
                    if decision.is_none() && is_held_out(&path) {
                        continue;
                    }
                    let name = path
                        .strip_prefix(root)
                        .unwrap_or(&path)
                        .with_extension("")
                        .to_string_lossy()
                        .into_owned();
                    out.sources.push(source(name, path));
                }
            }
            SetRequest::Files(paths) => {
                for path in paths {
                    if decision.is_none() && is_held_out(path) {
                        return Err(CorpusError::HeldOutGuarded);
                    }
                    out.sources.push(source(stem(path), path.clone()));
                }
            }
        }
        Ok(out)
    }

    fn benchmarks(
        &self,
        which: &[Benchmark],
        source: &dyn Fn(String, PathBuf) -> PatternSource,
        out: &mut Resolved,
    ) {
        for &benchmark in which {
            let name = benchmark.name().to_string();
            match self.benchmark_path(benchmark) {
                Ok(path) => out.sources.push(source(name, path)),
                Err(reason) => out.missing.push(Missing { name, reason }),
            }
        }
    }

    fn benchmark_path(&self, benchmark: Benchmark) -> Result<PathBuf, String> {
        match benchmark.source() {
            BenchmarkSource::Fixture(relative) => {
                let path = self.repo_root.join(relative);
                if path.is_file() {
                    Ok(path)
                } else {
                    Err(format!("missing fixture {relative}"))
                }
            }
            BenchmarkSource::Corpus { number, fallback } => {
                let from_corpus = match self.instagram() {
                    Ok(dir) => find_numbered(&dir, number).map_err(|e| e.to_string()),
                    Err(error) => Err(error.to_string()),
                };
                match (from_corpus, fallback) {
                    (Ok(Some(path)), _) => Ok(path),
                    (_, Some(relative)) => {
                        let path = self.repo_root.join(relative);
                        if path.is_file() {
                            Ok(path)
                        } else {
                            Err(format!("no corpus, and the fallback {relative} is missing"))
                        }
                    }
                    (Ok(None), None) => Err(format!("no file numbered {number} in the corpus")),
                    (Err(reason), None) => Err(reason),
                }
            }
        }
    }

    fn instagram(&self) -> Result<PathBuf, CorpusError> {
        let root = self.examples.as_deref().ok_or(CorpusError::NoCorpus)?;
        Ok(root.join(INSTAGRAM_DIR))
    }

    /// `instagram_data.csv`, empty when there is no corpus.
    pub fn published(&self) -> Result<Vec<Published>, CorpusError> {
        let Some(root) = self.examples.as_deref() else {
            return Ok(Vec::new());
        };
        let path = root.join("instagram_data.csv");
        match fs::read_to_string(&path) {
            Ok(text) => Ok(parse_published(&text)?),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(source) => Err(CorpusError::Io { path, source }),
        }
    }
}

fn in_instagram(dir: &Path) -> bool {
    dir.file_name().is_some_and(|name| name == INSTAGRAM_DIR)
}

fn stem(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn find_numbered(dir: &Path, number: &str) -> Result<Option<PathBuf>, CorpusError> {
    let mut found: Vec<PathBuf> = read_dir(dir)?
        .into_iter()
        .filter(|path| path.extension().is_some_and(|e| e == "fold"))
        .filter(|path| file_number(path) == Some(number))
        .collect();
    found.sort();
    Ok(found.into_iter().next())
}

fn read_dir(dir: &Path) -> Result<Vec<PathBuf>, CorpusError> {
    let io = |source| CorpusError::Io {
        path: dir.to_path_buf(),
        source,
    };
    let mut paths = Vec::new();
    for entry in fs::read_dir(dir).map_err(io)? {
        paths.push(entry.map_err(io)?.path());
    }
    paths.sort();
    Ok(paths)
}

/// Every `*.fold` under `root`, in path order.
pub fn fold_files(root: &Path) -> Result<Vec<PathBuf>, CorpusError> {
    let mut out = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for path in read_dir(&dir)? {
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|e| e == "fold") {
                out.push(path);
            }
        }
    }
    out.sort();
    Ok(out)
}
