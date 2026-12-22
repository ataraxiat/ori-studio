//! Make instructions (`implementation-plans/make-instructions.md`): the
//! sequencer (`oristudio-sequence`) over the Fold engine this module already
//! links, so the app loads one engine.
//!
//! - [`session`]: one run, from a crease pattern's FOLD text to a plan. Its
//!   forms are listed from the same import the Layer order dialog opens on
//!   (`io::Imports::open_read_fold`), the search runs in slices so Stop can
//!   arrive between them, and a stopped search still gives a plan.
//! - [`fold_draft`]: a plan as Fold steps, each replayed through
//!   `Bridge::apply` and checked against the state the plan says it lands;
//!   one mismatch refuses the whole draft.
//! - [`capabilities`]: what this build plans with, so the app reads its mode
//!   from the build and never from a constant of its own.

pub mod fold_draft;
pub mod session;

use oristudio_fold::FOLD_ENGINE_VERSION;
use oristudio_sequence::plan::{MOVE_SEARCH, PLAN_VERSION, TOOL_VERSION};
use serde::Serialize;
use wasm_bindgen::prelude::*;

use crate::to_js_value;

/// `sequenceCapabilities()`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Capabilities {
    pub plan_version: u32,
    pub tool_version: &'static str,
    pub engine_version: u32,
    /// Whether the build searches for named moves (the `move-search`
    /// feature); without it every plan is a known base or a guided collapse.
    pub move_search: bool,
}

pub fn capabilities() -> Capabilities {
    Capabilities {
        plan_version: PLAN_VERSION,
        tool_version: TOOL_VERSION,
        engine_version: FOLD_ENGINE_VERSION,
        move_search: MOVE_SEARCH,
    }
}

#[wasm_bindgen(js_name = sequenceCapabilities)]
pub fn sequence_capabilities() -> Result<JsValue, JsValue> {
    to_js_value(&capabilities())
}
