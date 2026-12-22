//! The `fs1` fingerprint's keys, which live in the engine so the sequencer
//! (`oristudio-sequence`) compares states by the same keys the app does.

pub use oristudio_fold::canonical::{canonical_keys, spatial_canonical_keys};
