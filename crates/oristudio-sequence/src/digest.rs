//! A reference to a state that survives renumbering.
//!
//! The engine numbers faces, edges and vertices by history, so two routes to
//! one state disagree on every id. This digest is the engine's own
//! `canonical_keys` (the app's `fs1` keys) less the crease marks and the
//! view (turn-over and rotation), which a plan step records separately.

use oristudio_fold::State;
use oristudio_fold::canonical::canonical_keys;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::fold_input::hex;

/// What a plan step says about a state: enough to find it again and to see
/// at a glance that a step changed something.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateRef {
    pub digest: String,
    pub mountains: usize,
    pub valleys: usize,
    pub faces: usize,
}

impl StateRef {
    pub fn of(state: &State) -> StateRef {
        let counts = state.crease_counts();
        StateRef {
            digest: digest(state),
            mountains: counts.mountain,
            valleys: counts.valley,
            faces: state.faces().len(),
        }
    }
}

pub fn digest(state: &State) -> String {
    let mut keys = keys(state);
    keys.sort();
    hex(&Sha256::digest(keys.join("\n").as_bytes()))
}

fn keys(state: &State) -> Vec<String> {
    canonical_keys(state)
        .into_iter()
        .filter(|key| !key.starts_with("m:") && !key.starts_with("v:"))
        .collect()
}
