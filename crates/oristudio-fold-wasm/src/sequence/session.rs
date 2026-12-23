//! One Make instructions run (`implementation-plans/make-instructions.md`,
//! sections 2 and 3): open a crease pattern's FOLD text, list its finished
//! forms, pick one (by the Layer order dialog or from the list), search in
//! slices, and build the plan and its Fold draft.
//!
//! The forms come from the same import the Layer order dialog opens on
//! (`io::Imports::open_read_fold`), so a dialog's Apply names one of them:
//! its relations decide a state of that import, whose order is a choice of
//! its completion, listed or not.
//!
//! [`Session`] is the run itself, with a caller's clock, for the native
//! tests; [`InstructionsSession`] puts it on the wasm boundary with the
//! page's clock.

use std::time::Duration;

use oristudio_fold::{CreasePatternInput, ImportSpace, SheetSegment};
use oristudio_sequence::fold_input::{FoldPattern, read_fold};
use oristudio_sequence::forms::{DEFAULT_ORDERS, FinishedForm, FormSet, OrderCount, Refusal};
use oristudio_sequence::paint::{back_svg, front_svg};
use oristudio_sequence::plan::{Plan, StopReason};
use oristudio_sequence::search::Search;
use oristudio_sequence::sequencer::{Clock, Limits, complete, known_bases};
use serde::{Deserialize, Serialize};
use serde_json::json;
use wasm_bindgen::prelude::*;

use super::fold_draft::{DraftRefused, FoldDraft, fold_draft};
use crate::io::{self, AdoptedPaper, Imports, IoCallError, LayerOpening};
use crate::wire::{Outcome, RefusalBody};
use crate::{js_error, parse, to_js_value};

/// A refusal the run answers with: the engine's or the sequencer's stable
/// code, and its words.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SessionRefusal {
    pub code: String,
    pub message: String,
}

impl SessionRefusal {
    fn of(refusal: &Refusal) -> SessionRefusal {
        SessionRefusal {
            code: refusal.code.clone(),
            message: refusal.message.clone(),
        }
    }

    fn of_wire(refusal: &crate::wire::Refusal) -> SessionRefusal {
        let message = match &*refusal.refusal {
            RefusalBody::Engine(engine) => engine.to_string(),
            RefusalBody::Line(line) => line.to_string(),
            RefusalBody::Bridge(bridge) => bridge.to_string(),
            other => other.code().to_string(),
        };
        SessionRefusal {
            code: refusal.code().to_string(),
            message,
        }
    }
}

/// `{ status: 'ok', … }` or `{ status: 'refused', refusal: { code, message } }`.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Answer<T> {
    Ok(T),
    Refused { refusal: SessionRefusal },
}

impl<T> Answer<T> {
    fn refused(refusal: SessionRefusal) -> Answer<T> {
        Answer::Refused { refusal }
    }
}

/// Why a run did not open: the pattern was refused, or the call was wrong.
#[derive(Debug)]
pub enum OpenError {
    Refused(SessionRefusal),
    Mistake(IoCallError),
}

/// `forms()`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Forms {
    pub count: OrderCount,
    /// How many orders are listed, for `form_pictures` and `pick_listed`.
    pub listed: usize,
    /// There are orders beyond the listed ones.
    pub more: bool,
}

/// `formPictures(listed)`: the form seen from the front and from the back.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Pictures {
    pub front: String,
    pub back: String,
}

/// The order picked, as its choice vector (`Plan.order`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Picked {
    pub choice: Vec<usize>,
}

/// `search(budgetMs)`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub states: u64,
    pub elapsed_ms: f64,
    /// Why the search is over, as the plan spells it; null while it runs.
    pub done: Option<StopReason>,
}

/// `complete()`: the plan, and its Fold draft or why there is none.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Completed {
    pub plan: Plan,
    #[serde(flatten)]
    pub draft: Drafted,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Drafted {
    FoldDraft(FoldDraft),
    FoldDraftRefused(DraftRefused),
}

/// Where a run is: choosing its form, or searching from the one picked.
enum Stage {
    Choosing,
    Searching {
        form: Box<FinishedForm>,
        search: Box<Search<'static>>,
        started_ms: f64,
    },
}

/// One Make instructions run over one crease pattern.
pub struct Session {
    imports: Imports,
    import: u32,
    forms: FormSet,
    paper: AdoptedPaper,
    limits: Limits,
    stage: Stage,
}

impl Session {
    /// Read `fold_text`, Edit's FOLD export of the pattern, import it on the
    /// flat sheet it adopts and list its orders. `cp_json` is the same
    /// pattern as Edit holds it, which the Layer order dialog folds.
    ///
    /// The text is in Edit's frame: the CP kernel's FOLD writer keeps the
    /// kernel's y-down model coordinates, and Edit, Import CP and the dialog
    /// read them back so ([`crate::io::kernel::input_of_model`]). `read_fold`
    /// reads a FOLD file y-up, so its reading is Edit's pattern mirrored, and
    /// a plan over it would put every crease where Edit has none. Its
    /// segments are imported here as the kernel's model space, and its `F`
    /// lines, kept in the text's coordinates, are put on the sheet the import
    /// places them on.
    pub fn open(fold_text: &str, cp_json: &str, limits: Limits) -> Result<Session, OpenError> {
        let read = read_fold(fold_text)
            .map_err(|error| OpenError::Refused(SessionRefusal::of(&Refusal::read(&error))))?;
        let input = CreasePatternInput {
            space: ImportSpace::Model,
            segments: read.input.segments.clone(),
        };
        let mut imports = Imports::new();
        let opened = imports
            .open_read_fold(&input, cp_json.to_string(), &io::Limits::default())
            .map_err(OpenError::Mistake)?;
        let opened = match opened {
            Outcome::Ok(opened) => opened,
            Outcome::Refused(refusal) => {
                return Err(OpenError::Refused(SessionRefusal::of_wire(&refusal)));
            }
        };
        let paper = opened.paper.ok_or_else(|| {
            OpenError::Mistake(IoCallError::Defect {
                code: "sequence_internal",
                message: "an import on the flat sheet adopts no paper".to_string(),
            })
        })?;
        let (imported, completions) = imports
            .completed(opened.import)
            .map_err(OpenError::Mistake)?;
        let on_sheet = |line: &SheetSegment| {
            SheetSegment::new(imported.to_sheet(line.a), imported.to_sheet(line.b))
        };
        let pattern = FoldPattern {
            flat_lines: read.flat_lines.iter().map(on_sheet).collect(),
            input,
            ..read
        };
        let forms = FormSet::over(
            &pattern,
            imported.clone(),
            completions.clone(),
            DEFAULT_ORDERS,
        );
        Ok(Session {
            imports,
            import: opened.import,
            forms,
            paper,
            limits,
            stage: Stage::Choosing,
        })
    }

    pub fn forms(&self) -> Forms {
        Forms {
            count: self.forms.count(),
            listed: self.forms.len(),
            more: self.forms.more(),
        }
    }

    /// The listed form `listed`, for the list the run falls back to when
    /// the Layer order dialog cannot open.
    pub fn form(&self, listed: usize) -> Result<FinishedForm, IoCallError> {
        self.listed(listed)?;
        self.forms.form(listed).map_err(defect)
    }

    pub fn form_pictures(&self, listed: usize) -> Result<Pictures, IoCallError> {
        let form = self.form(listed)?;
        Ok(Pictures {
            front: front_svg(&form.state),
            back: back_svg(&form.state),
        })
    }

    /// The Layer order dialog's opening on the first listed order, as Import
    /// CP's: refused as `import_layer_unavailable` when Edit's fold of the
    /// creases does not trace the import's faces.
    pub fn layer_opening(&mut self) -> Result<Answer<LayerOpening>, IoCallError> {
        let first = self.listed(0)?.clone();
        Ok(match self.imports.layer_opening(self.import, &first)? {
            Outcome::Ok(opening) => Answer::Ok(opening),
            Outcome::Refused(refusal) => Answer::refused(SessionRefusal::of_wire(&refusal)),
        })
    }

    /// Pick the order the dialog's Apply chose, `relations` over the faces
    /// of the opening whose digest is `digest`, and start the search.
    pub fn pick_from_dialog(
        &mut self,
        digest: &str,
        relations: &[u32],
        clock: &dyn Clock,
    ) -> Result<Answer<Picked>, IoCallError> {
        let decided = self
            .imports
            .decide_layer_order(self.import, digest, relations, None)?;
        let state = match decided {
            Outcome::Ok(state) => state,
            Outcome::Refused(refusal) => {
                return Ok(Answer::refused(SessionRefusal::of_wire(&refusal)));
            }
        };
        let (_, completions) = self.imports.completed(self.import)?;
        let Some(choice) = completions.choice_of(state.order()) else {
            return Ok(Answer::refused(SessionRefusal {
                code: "sequence_order_unlisted".to_string(),
                message: "the order chosen is past the orders the completion lists".to_string(),
            }));
        };
        Ok(self.pick(choice, clock))
    }

    /// Pick the listed order `listed` and start the search.
    pub fn pick_listed(
        &mut self,
        listed: usize,
        clock: &dyn Clock,
    ) -> Result<Answer<Picked>, IoCallError> {
        let choice = self.listed(listed)?.clone();
        Ok(self.pick(choice, clock))
    }

    /// Search for up to `budget_ms` more.
    pub fn search(&mut self, budget_ms: f64, clock: &dyn Clock) -> Result<Progress, IoCallError> {
        if !(budget_ms.is_finite() && budget_ms >= 0.0) {
            return Err(IoCallError::invalid(
                "the budget must be a number of milliseconds, 0 or more",
            ));
        }
        let Stage::Searching {
            search, started_ms, ..
        } = &mut self.stage
        else {
            return Err(no_form());
        };
        let until = clock.now_ms() + budget_ms;
        let done = search.advance(&self.limits, clock, until);
        Ok(Progress {
            states: search.states(),
            elapsed_ms: clock.now_ms() - *started_ms,
            done,
        })
    }

    /// The owner stopped the search: the plan is built from what it found.
    pub fn stop(&mut self) {
        if let Stage::Searching { search, .. } = &mut self.stage {
            search.stop();
        }
    }

    /// The plan from what the search found, a search still running counted
    /// as stopped, and its Fold draft. The run then chooses again.
    pub fn complete(&mut self, clock: &dyn Clock) -> Result<Completed, IoCallError> {
        let Stage::Searching {
            form,
            search,
            started_ms,
        } = std::mem::replace(&mut self.stage, Stage::Choosing)
        else {
            return Err(no_form());
        };
        let plan = complete(&form, search.finish(), started_ms, clock).plan;
        let draft = match fold_draft(&plan, &self.paper) {
            Ok(draft) => Drafted::FoldDraft(draft),
            Err(refused) => Drafted::FoldDraftRefused(refused),
        };
        Ok(Completed { plan, draft })
    }

    fn pick(&mut self, choice: Vec<usize>, clock: &dyn Clock) -> Answer<Picked> {
        let form = match self.forms.form_of_choice(&choice) {
            Ok(form) => form,
            Err(refusal) => return Answer::refused(SessionRefusal::of(&refusal)),
        };
        let started_ms = clock.now_ms();
        let search = Search::start(
            &form.state,
            &form.flat_lines,
            known_bases().as_ref().ok(),
            clock,
        );
        self.stage = Stage::Searching {
            form: Box::new(form),
            search: Box::new(search),
            started_ms,
        };
        Answer::Ok(Picked { choice })
    }

    fn listed(&self, listed: usize) -> Result<&Vec<usize>, IoCallError> {
        self.forms.choices().get(listed).ok_or_else(|| {
            IoCallError::invalid(format!(
                "no listed order {listed}: {} are listed",
                self.forms.len()
            ))
        })
    }
}

fn no_form() -> IoCallError {
    IoCallError::invalid("no form is picked: pick one first")
}

fn defect(refusal: Refusal) -> IoCallError {
    IoCallError::Defect {
        code: "sequence_internal",
        message: refusal.to_string(),
    }
}

// ---------------------------------------------------------------------------
// The wasm boundary

/// The page's clock.
struct PageClock;

impl Clock for PageClock {
    fn now_ms(&self) -> f64 {
        crate::ops_crimp_tuck::clock::now_ms()
    }
}

/// `{ maxStates, timeBudgetMs }`.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LimitsInput {
    max_states: u64,
    time_budget_ms: f64,
}

impl LimitsInput {
    fn limits(self) -> Result<Limits, IoCallError> {
        let time_budget = Duration::try_from_secs_f64(self.time_budget_ms / 1000.0)
            .map_err(|_| IoCallError::invalid("timeBudgetMs must be 0 or more milliseconds"))?;
        Ok(Limits {
            max_states: self.max_states,
            time_budget,
        })
    }
}

/// [`Session`] on the wasm boundary. See the TypeScript sketch in `lib.rs`.
#[wasm_bindgen]
pub struct InstructionsSession {
    inner: Session,
}

#[wasm_bindgen]
impl InstructionsSession {
    /// Throws `{ status: 'refused', refusal }` for a pattern the sequencer or
    /// the engine refuses, and `{ code, message }` for a wrong call.
    pub fn open(
        fold_text: &str,
        cp_json: &str,
        limits: JsValue,
    ) -> Result<InstructionsSession, JsValue> {
        let limits = parse::<LimitsInput>("limits", limits)?
            .limits()
            .map_err(thrown)?;
        match Session::open(fold_text, cp_json, limits) {
            Ok(inner) => Ok(InstructionsSession { inner }),
            Err(OpenError::Refused(refusal)) => Err(to_js_value(
                &json!({ "status": "refused", "refusal": refusal }),
            )?),
            Err(OpenError::Mistake(error)) => Err(thrown(error)),
        }
    }

    pub fn forms(&self) -> Result<JsValue, JsValue> {
        to_js_value(&self.inner.forms())
    }

    #[wasm_bindgen(js_name = formPictures)]
    pub fn form_pictures(&self, listed: usize) -> Result<JsValue, JsValue> {
        to_js_value(&self.inner.form_pictures(listed).map_err(thrown)?)
    }

    #[wasm_bindgen(js_name = layerOpening)]
    pub fn layer_opening(&mut self) -> Result<JsValue, JsValue> {
        to_js_value(&self.inner.layer_opening().map_err(thrown)?)
    }

    #[wasm_bindgen(js_name = pickFromDialog)]
    pub fn pick_from_dialog(
        &mut self,
        digest: &str,
        relations: &[u32],
    ) -> Result<JsValue, JsValue> {
        to_js_value(
            &self
                .inner
                .pick_from_dialog(digest, relations, &PageClock)
                .map_err(thrown)?,
        )
    }

    #[wasm_bindgen(js_name = pickListed)]
    pub fn pick_listed(&mut self, listed: usize) -> Result<JsValue, JsValue> {
        to_js_value(&self.inner.pick_listed(listed, &PageClock).map_err(thrown)?)
    }

    pub fn search(&mut self, budget_ms: f64) -> Result<JsValue, JsValue> {
        to_js_value(&self.inner.search(budget_ms, &PageClock).map_err(thrown)?)
    }

    pub fn stop(&mut self) {
        self.inner.stop();
    }

    pub fn complete(&mut self) -> Result<JsValue, JsValue> {
        to_js_value(&self.inner.complete(&PageClock).map_err(thrown)?)
    }
}

fn thrown(error: IoCallError) -> JsValue {
    js_error(error.code(), error.to_string())
}
