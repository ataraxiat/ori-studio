#![allow(dead_code)]

use std::cell::Cell;
use std::path::{Path, PathBuf};

use oristudio_sequence::corpus::CORPUS_VARIABLE;
use oristudio_sequence::corpus_fs::Corpus;
use oristudio_sequence::sequencer::Clock;

pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Flat-Folder's `examples`, or `None` with a printed message.
pub fn corpus_dir() -> Option<PathBuf> {
    match std::env::var_os(CORPUS_VARIABLE) {
        Some(dir) => Some(PathBuf::from(dir)),
        None => {
            eprintln!("skipped: {CORPUS_VARIABLE} is unset");
            None
        }
    }
}

pub fn corpus() -> Corpus {
    Corpus::new(
        std::env::var_os(CORPUS_VARIABLE).map(PathBuf::from),
        repo_root(),
    )
}

pub fn kabuto_fixture() -> String {
    let path = repo_root().join("tests/fixtures/flat-folder/kabuto.fold");
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// A clock that moves 1 ms each time it is read.
pub struct StepClock(Cell<f64>);

impl StepClock {
    pub fn new() -> StepClock {
        StepClock(Cell::new(0.0))
    }
}

impl Clock for StepClock {
    fn now_ms(&self) -> f64 {
        let now = self.0.get();
        self.0.set(now + 1.0);
        now
    }
}
