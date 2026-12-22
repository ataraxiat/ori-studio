//! Crease pattern to folding instructions: the plan format, the corpus
//! harness and the sequencer's entry point.
//!
//! The design is (`docs/specs/2026-12-22-crease-pattern-instructions-design.md`):
//! the harness came before the search. [`sequencer::plan`] searches
//! backwards from the finished form, stops at a flat sheet, a known base or a
//! guided collapse, and returns only a plan its final proof replays.
//!
//! The library reads no clock, file or environment variable, so it can be
//! built for `wasm32-unknown-unknown` later. The one exception is
//! [`corpus_fs`], which exists only off `wasm32`; the command-line report and
//! the tests supply the clock and the corpus location.

pub mod assemble;
pub mod bases;
pub mod corpus;
#[cfg(not(target_arch = "wasm32"))]
pub mod corpus_fs;
pub mod creasing;
pub mod digest;
pub mod equality;
pub mod family;
pub mod final_proof;
pub mod fold_input;
pub mod forms;
pub mod gate;
pub mod guided;
pub mod harness;
pub mod paint;
pub mod plan;
pub mod plan_op;
pub mod prove;
pub mod report;
pub mod rewrite;
pub mod search;
pub mod sequencer;
pub mod signature;
pub mod symmetry;
