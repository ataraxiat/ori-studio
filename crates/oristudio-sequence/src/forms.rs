//! Finished forms (spec 6.1): the layer orders a crease pattern folds to.
//!
//! The engine imports the pattern, completes its layer orders per independent
//! component, and lists them. A form is one pick: a choice vector, one index
//! into each component's orders, and the state it gives. The index of a form
//! in its [`FormSet`] is the position of its choice in the engine's
//! enumeration order, which is what the report calls "order N". A form named
//! by its choice past the listed ones ([`FormSet::form_of_choice`]) has none.

use oristudio_fold::anchor::SheetSegment;
use oristudio_fold::{
    CompletionLimits, Completions, ImportRefusal, ImportTarget, ImportedPattern, StartSide, State,
};
use serde::{Deserialize, Serialize};

use crate::equality::{Mode, same_form};
use crate::fold_input::FoldPattern;

/// The spec's harness tries this many orders per pattern.
pub const DEFAULT_ORDERS: usize = 16;

/// Where the engine refused a pattern, and why, in its own words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("{message} ({code})")]
pub struct Refusal {
    pub stage: RefusalStage,
    /// The engine's stable code, e.g. `import_no_order`.
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefusalStage {
    Read,
    Import,
    Completion,
    State,
}

impl Refusal {
    pub fn read(error: &crate::fold_input::FoldReadError) -> Refusal {
        Refusal {
            stage: RefusalStage::Read,
            code: error.code().to_string(),
            message: error.to_string(),
        }
    }

    fn engine(stage: RefusalStage, refusal: &ImportRefusal) -> Refusal {
        Refusal {
            stage,
            code: refusal.code().to_string(),
            message: refusal.to_string(),
        }
    }
}

/// How many layer orders a pattern has. When `exact` is false the number is a
/// lower bound: a component listed more than the cap, or the product
/// saturated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderCount {
    pub orders: u64,
    pub exact: bool,
}

/// The finished state under one layer order.
#[derive(Debug, Clone)]
pub struct FinishedForm {
    /// Position in the set's enumeration order, when it is known: none for
    /// an order named by its choice past the listed ones.
    pub index: Option<usize>,
    /// One index per component of the completion: the order's identity.
    pub choice: Vec<usize>,
    pub state: State,
    /// Hash of the pattern this form folds, for the plan.
    pub input_hash: String,
    /// The pattern's `F` lines, which the form does not fold.
    pub flat_lines: Vec<SheetSegment>,
}

/// A pattern's layer orders, enumerated up to a cap.
#[derive(Debug)]
pub struct FormSet {
    pattern: ImportedPattern,
    completions: Completions,
    choices: Vec<Vec<usize>>,
    more: bool,
    input_hash: String,
    flat_lines: Vec<SheetSegment>,
}

impl FormSet {
    /// Import and complete `pattern`, listing its first `cap` orders.
    pub fn enumerate(
        pattern: &FoldPattern,
        cap: usize,
        limits: &CompletionLimits,
    ) -> Result<FormSet, Refusal> {
        let imported = ImportedPattern::new(
            &pattern.input,
            ImportTarget::Empty {
                start: StartSide::Front,
            },
        )
        .map_err(|refusal| Refusal::engine(RefusalStage::Import, &refusal))?;
        let completions = imported
            .complete(limits)
            .map_err(|refusal| Refusal::engine(RefusalStage::Completion, &refusal))?;
        Ok(FormSet::over(pattern, imported, completions, cap))
    }

    /// The forms of `pattern` as `imported` and `completions` read it,
    /// listing its first `cap` orders: for a caller that imported it already,
    /// so its other uses of the import and this set agree on every face.
    pub fn over(
        pattern: &FoldPattern,
        imported: ImportedPattern,
        completions: Completions,
        cap: usize,
    ) -> FormSet {
        let (choices, more) = completions.picks(cap.max(1));
        FormSet {
            pattern: imported,
            completions,
            choices,
            more,
            input_hash: pattern.hash.clone(),
            flat_lines: pattern.flat_lines.clone(),
        }
    }

    pub fn count(&self) -> OrderCount {
        let count = self.completions.count();
        OrderCount {
            orders: count.orders.min(oristudio_fold::ChoiceCount::MAX_SENT),
            exact: count.exact && count.orders <= oristudio_fold::ChoiceCount::MAX_SENT,
        }
    }

    /// The listed choice vectors, in enumeration order.
    pub fn choices(&self) -> &[Vec<usize>] {
        &self.choices
    }

    /// There are orders beyond the ones listed.
    pub fn more(&self) -> bool {
        self.more
    }

    pub fn len(&self) -> usize {
        self.choices.len()
    }

    pub fn is_empty(&self) -> bool {
        self.choices.is_empty()
    }

    pub fn form(&self, index: usize) -> Result<FinishedForm, Refusal> {
        let internal = |message: &str| Refusal {
            stage: RefusalStage::State,
            code: "import_internal".to_string(),
            message: message.to_string(),
        };
        let choice = self
            .choices
            .get(index)
            .ok_or_else(|| internal("no such order in the set"))?;
        let order = self
            .completions
            .order(choice)
            .ok_or_else(|| internal("the completion does not give its own choice an order"))?;
        let state = self
            .pattern
            .state(order)
            .map_err(|refusal| Refusal::engine(RefusalStage::State, &refusal))?;
        Ok(self.finished(Some(index), choice.clone(), state))
    }

    /// The form under the order `choice` picks, one index into each
    /// component's orders, listed or not.
    pub fn form_of_choice(&self, choice: &[usize]) -> Result<FinishedForm, Refusal> {
        let order = self.completions.order(choice).ok_or_else(|| Refusal {
            stage: RefusalStage::State,
            code: "import_internal".to_string(),
            message: format!("the choice {choice:?} names no order of the pattern"),
        })?;
        let state = self
            .pattern
            .state(order)
            .map_err(|refusal| Refusal::engine(RefusalStage::State, &refusal))?;
        let index = self.choices.iter().position(|listed| listed == choice);
        Ok(self.finished(index, choice.to_vec(), state))
    }

    fn finished(&self, index: Option<usize>, choice: Vec<usize>, state: State) -> FinishedForm {
        FinishedForm {
            index,
            choice,
            state,
            input_hash: self.input_hash.clone(),
            flat_lines: self.flat_lines.clone(),
        }
    }

    /// The first of the pattern's first `cap` orders whose state is
    /// `target`'s form, flat creases and the view ignored: how the harness
    /// finds an order it knows by its state rather than by its index.
    pub fn find(&self, target: &State, cap: usize) -> Option<FinishedForm> {
        let (choices, _) = self.completions.picks(cap.max(1));
        choices.into_iter().enumerate().find_map(|(index, choice)| {
            let state = self.pattern.state(self.completions.order(&choice)?).ok()?;
            same_form(&state, target, Mode::Search)
                .is_ok()
                .then(|| self.finished(Some(index), choice, state))
        })
    }
}
