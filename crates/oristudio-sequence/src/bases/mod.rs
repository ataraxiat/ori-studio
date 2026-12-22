//! Known bases (spec 6.3): where the backwards search may stop and use a
//! stored sequence instead.
//!
//! Each base is a forward [`PlanSequence`] from a blank square, a data file
//! beside this module, read with `include_str!` so it works on wasm. Its
//! form is what the engine lands when it replays that sequence. A state is
//! a known base when it is that form under one of the sixteen [`Variant`]s,
//! compared as the search compares states; the sequence transformed by the
//! same variant then replays onto it.
//!
//! The data files are written by `tests/bases.rs` (`REGENERATE_BASES=1`),
//! which also says, base by base, which moves the engine took.

use oristudio_fold::{CreaseKind, Letter, Sheet, State};

use crate::equality::{Mode, runs, same_form};
use crate::plan::KnownBase;
use crate::plan_op::{PlanSequence, ReplayStopped};
use crate::symmetry::Variant;

pub const ALL: [KnownBase; 7] = [
    KnownBase::Kite,
    KnownBase::Blintz,
    KnownBase::Preliminary,
    KnownBase::Waterbomb,
    KnownBase::Fish,
    KnownBase::Bird,
    KnownBase::Frog,
];

/// The base's data file, beside this module.
pub fn file_name(base: KnownBase) -> &'static str {
    match base {
        KnownBase::Kite => "kite.json",
        KnownBase::Blintz => "blintz.json",
        KnownBase::Preliminary => "preliminary.json",
        KnownBase::Waterbomb => "waterbomb.json",
        KnownBase::Fish => "fish.json",
        KnownBase::Bird => "bird.json",
        KnownBase::Frog => "frog.json",
    }
}

fn text(base: KnownBase) -> &'static str {
    match base {
        KnownBase::Kite => include_str!("kite.json"),
        KnownBase::Blintz => include_str!("blintz.json"),
        KnownBase::Preliminary => include_str!("preliminary.json"),
        KnownBase::Waterbomb => include_str!("waterbomb.json"),
        KnownBase::Fish => include_str!("fish.json"),
        KnownBase::Bird => include_str!("bird.json"),
        KnownBase::Frog => include_str!("frog.json"),
    }
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum BaseError {
    #[error("the {base:?} base's data does not read: {message}")]
    Read { base: KnownBase, message: String },
    #[error("the {base:?} base under {variant:?} does not replay: {stopped}")]
    Replay {
        base: KnownBase,
        variant: Variant,
        stopped: ReplayStopped,
    },
}

/// The stored sequence of `base`.
pub fn sequence(base: KnownBase) -> Result<PlanSequence, BaseError> {
    serde_json::from_str(text(base)).map_err(|e| BaseError::Read {
        base,
        message: e.to_string(),
    })
}

/// A state recognised as a known base: which, under which variant, and the
/// stored sequence transformed by it, which replays onto the state.
#[derive(Debug, Clone)]
pub struct BaseMatch {
    pub base: KnownBase,
    pub variant: Variant,
    pub sequence: PlanSequence,
}

struct Form {
    base: KnownBase,
    variant: Variant,
    sequence: PlanSequence,
    state: State,
    letters: (usize, usize),
}

/// Every known base under every variant, replayed once.
pub struct KnownBases {
    forms: Vec<Form>,
}

impl KnownBases {
    pub fn load() -> Result<KnownBases, BaseError> {
        let mut forms = Vec::new();
        for base in ALL {
            let stored = sequence(base)?;
            for variant in Variant::all() {
                let sequence = stored.transformed(variant);
                let state = sequence
                    .replay(Sheet::square())
                    .map_err(|stopped| BaseError::Replay {
                        base,
                        variant,
                        stopped,
                    })?
                    .pop()
                    .ok_or(BaseError::Read {
                        base,
                        message: "no state".to_string(),
                    })?;
                forms.push(Form {
                    base,
                    variant,
                    letters: letters(&state),
                    sequence,
                    state,
                });
            }
        }
        Ok(KnownBases { forms })
    }

    /// The first base and variant whose form `state` is, flat creases and
    /// the view ignored.
    pub fn find(&self, state: &State) -> Option<BaseMatch> {
        let counted = letters(state);
        self.forms
            .iter()
            .filter(|form| form.letters == counted)
            .find(|form| same_form(&form.state, state, Mode::Search).is_ok())
            .map(|form| BaseMatch {
                base: form.base,
                variant: form.variant,
                sequence: form.sequence.clone(),
            })
    }
}

/// How many mountain and valley runs a state has: a cheap filter before the
/// full comparison.
fn letters(state: &State) -> (usize, usize) {
    runs(state, CreaseKind::is_folded)
        .iter()
        .fold((0, 0), |(m, v), run| match run.kind {
            CreaseKind::Folded(Letter::Mountain) => (m + 1, v),
            _ => (m, v + 1),
        })
}
