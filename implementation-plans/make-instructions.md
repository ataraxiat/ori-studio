# Make instructions (Phase 4)

## Goal

The owner opens a crease pattern in Edit and chooses Make instructions. The app runs the sequencer from `crates/oristudio-sequence` with progress and Stop. It shows the plan status first, then the steps with their accuracy labels. From the plan, the owner builds References cards for the precreases, a Fold sequence, and a Diagram document that exports to PDF. No step claims more than the Fold engine proved. The spec is `docs/specs/2026-12-22-crease-pattern-instructions-design.md`, sections 6.1, 6.5 to 6.7, 7.7, 8.4, 9 and 10. The app surfaces are in `research/cp-instructions-app-map.md`.

This design was chosen in an arena of four candidate designs (Opus, Sonnet, Haiku and GLM-5.3) with a Sonnet cross-judge. The synthesis note at the end names the base and each graft.

## Usage

1. The owner has a crease pattern in Edit. Every crease has a mountain or valley letter, because `read_fold` refuses unassigned creases and Phase 5's Continue blocks them.
2. Crease Pattern > Make instructions (`cp.makeInstructions`) opens the Instructions dialog. If the document already has a plan, the dialog shows it with its freshness and a Make again button. Otherwise the run starts.
3. The dialog exports the pattern as FOLD text and opens a sequence session in a new worker. The worker lists the finished forms.
4. One form: the run continues. Several forms: the existing Layer order dialog opens over the folded pictures, and Apply picks one. If that dialog cannot open on the pattern (`import_layer_unavailable`), the Instructions dialog shows a numbered list with front and back pictures instead. No forms: the dialog shows Failed with the engine's reason.
5. The search runs in slices. The dialog shows "Searching for moves" with states searched (of the state limit) and time (of the budget). Stop ends the search, and the plan is built from what the search found, with the stop reason `stopped`. Cancel ends the run at any stage, and the previous plan stays.
6. After the search, one call builds the plan: known base or guided collapse, crease locating, the final proof, and the Fold draft replay. The dialog shows "Locating creases and replaying the sequence". Only Cancel works here.
7. The plan view shows, in order: the status (`move_by_move`, `collapse_then_moves`, `collapse_only` or `failed`), the summary, the line "Named moves are not available in this build" when the build has no move search, an out-of-date banner when one applies, and the steps with their sentences and labels.
8. Three verbs build the outputs: References cards, Fold sequence and Diagram. Each verb adds new documents and never deletes or replaces documents the owner already has.

Call sites:

```ts
// apps/web/src/commands/menuActions.ts
case 'cp.makeInstructions':
  openInstructionsDialog();
  return true;

// apps/web/src/cp-workspace/instructions/useInstructionsRun.ts
const outcome = await runInstructions({
  foldText: await exportFoldForInstructions(),
  chooseForm: (forms) => chooseFormInLayerOrderDialog(forms),
  limits: DEFAULT_INSTRUCTION_LIMITS,
  signal: run.signal,
  onProgress: run.setProgress,
});

// apps/web/src/cp-workspace/instructions/buildInstructionsOutputs.ts
const built = await buildInstructionsOutputs(record, { cards: true, foldSequence: true, diagram: true });
```

## Approach

### 1. The bridge lives in `oristudio-fold-wasm`

All four candidates agree. That module already links the Fold engine (about 3 MB), so a second wasm module duplicates the engine. A new folder `crates/oristudio-fold-wasm/src/sequence/` holds the session, the capabilities call and the Fold draft.

`oristudio-sequence` gets the Cargo feature `move-search`. Without it, `Family::ALL` is empty, so the search expands nothing and the plan is a known base or a guided collapse (spec 8.4). Until the spec 8.3 decision, the default features include `move-search`, so tests and the harness do not change. In guided-collapse-only mode, the default becomes empty and the move tests run with `--features move-search`, as spec 8.4 says.

`oristudio-fold-wasm` depends on `oristudio-sequence` with `default-features = false` and forwards a feature of the same name. The npm script `build:oristudio-fold-wasm` passes the feature in move-by-move mode only. The build reports its own mode through `sequence_capabilities().moveSearch`, which reads `cfg!(feature = "move-search")`. No TypeScript constant repeats it. A script test compares the sequence crate's default features with the npm script's flag, so the two cannot drift.

Before and after the change, record the raw and gzip size of `oristudio_fold_wasm_bg.wasm` in the decision log.

```rust
// crates/oristudio-sequence/src/family/mod.rs
#[cfg(feature = "move-search")]
pub const ALL: &'static [Family] = &[Family::Plain, Family::Reverse];
#[cfg(not(feature = "move-search"))]
pub const ALL: &'static [Family] = &[];

// crates/oristudio-fold-wasm/src/sequence/mod.rs
#[wasm_bindgen(js_name = sequenceCapabilities)]
pub fn sequence_capabilities() -> JsValue; // { planVersion, toolVersion, engineVersion, moveSearch }
```

### 2. The search runs in slices, and Stop keeps what it found

Today `search()` is one synchronous call. A worker cannot read a Stop message during that call. The search loop is twelve lines over a `Run` struct (`search.rs:106`), so it becomes a resumable `Search`. `search()` stays as a wrapper that runs one slice with no deadline. The harness, the gate tests and the app then share one pipeline.

```rust
// crates/oristudio-sequence/src/search.rs
pub struct Search { /* the former Run: nodes, visited, frontier, bases, states, started_ms */ }
impl Search {
    pub fn start(finished: &State, bases: Option<&'static KnownBases>, clock: &dyn Clock) -> Search;
    /// Search until `until_ms`, a limit, or the end. `Some` once the search is over.
    pub fn advance(&mut self, limits: &Limits, clock: &dyn Clock, until_ms: f64) -> Option<StopReason>;
    pub fn states(&self) -> u64;
    pub fn finish(self, reason: StopReason) -> SearchResult;
}

// crates/oristudio-sequence/src/sequencer.rs
/// The part of `sequence` after the search: rank, base or collapse, assemble, prove.
pub fn complete(form: &FinishedForm, searched: SearchResult, started_ms: f64, clock: &dyn Clock) -> Sequenced;

// crates/oristudio-sequence/src/plan.rs
pub enum StopReason { /* ... */ Stopped } // the owner stopped the search
```

A test pins determinism: for the kabuto's orders and one frog-lily order, a search in 5 ms slices and a search in one call give byte-identical plans when the state limit or completion ends the search. A time-limited search is not deterministic today, and that does not change.

`PLAN_VERSION` stays 1. `Stopped` is a new value of an existing field, and no plan was saved by an app before Phase 4.

The worker lifecycle follows `precreaseRuntime.ts`. Each run starts a new `sequenceWorker.ts` over the existing generated fold-wasm glue and gets a `runId`. Every call races against worker loss. The TypeScript driver calls `search(100)` in a loop and reports each result as progress. Stop means the driver calls `stop()` and then `complete()`. Cancel, or closing the dialog, terminates the worker. A result from an old `runId` is dropped. A plan that arrives after the pattern changed is kept and shown out of date, because it is a true plan for the revision it names. One run at a time: a second Make instructions while a run is live opens the dialog on that run.

### 3. The layer-order choice reaches the sequencer as a choice vector

The Layer order dialog answers with face-pair relations over its own fold of the creases. The Fold import path already maps those relations to the engine's pattern (`io/imports.rs:903`, `ImportedFaces::to_imported`, `oriedita_face_seeds`, `decided_by`). The session reuses that path, so there is one face-matching implementation:

- `Imports` gains `open_read_fold`, which opens an import from the sequencer's own `read_fold` input. The `FormSet` is built from that same import, so the dialog and the sequencer work on one reading of the pattern.
- `Imports::pick_layer_order` splits in two. `decide_layer_order` returns the decided `State` (everything before `land_held_op`). `pick_layer_order` calls it and then lands the state, as today.
- The session maps the decided state to a choice with `WitnessOrder::of_state` and `Completions::choice_of`, and gets the form with a new `FormSet::form_of_choice`. That works for any valid order, including orders past the listed cap. `Plan.order` already stores the choice vector.
- A form picked outside the listed choices has no list index. Represent that honestly. Do not invent an index.

```rust
// crates/oristudio-fold-wasm/src/sequence/session.rs
#[wasm_bindgen]
pub struct InstructionsSession { /* imports, import id, forms, picked, search, limits */ }
#[wasm_bindgen]
impl InstructionsSession {
    pub fn open(fold_text: &str, cp_json: &str, limits: JsValue) -> Result<InstructionsSession, JsValue>;
    pub fn forms(&self) -> JsValue;                     // { count: { orders, exact }, listed, more }
    pub fn form_pictures(&self, listed: usize) -> JsValue;   // fallback list: { front, back } SVG
    pub fn layer_opening(&mut self) -> JsValue;         // LayerOpening, or refused import_layer_unavailable
    pub fn pick_from_dialog(&mut self, digest: &str, relations: &[u32]) -> JsValue; // { choice } or refused
    pub fn pick_listed(&mut self, listed: usize) -> JsValue;
    pub fn search(&mut self, budget_ms: f64) -> JsValue;     // { states, elapsedMs, done: StopReason | null }
    pub fn stop(&mut self);
    pub fn complete(&mut self) -> JsValue;              // { plan, foldDraft } or { plan, foldDraftRefused }
}
```

### 4. The plan view is a dialog

Three of the four candidates chose a dialog. The plan view has no canvas, viewport or document of its own. It is a report with a few verbs, the same shape as the Layer order dialog, which is a store-backed dialog mounted at the app root. A dialog also stays outside `components/panels/` and its line cap.

The dialog shows the status first (spec 7.7), then the summary, the build notice, the freshness banner, the steps and the verbs. The parts follow the AGENTS.md panel table even though this is not a panel. The verbs come from a React-free action catalog (`instructionsActions.ts`, after `foldedFigureActions.ts`). Store bindings live in `use*` hooks. Freshness and step rows are pure modules with unit tests. Presentation is in child components with CSS modules. There is no `keydown` listener.

### 5. The three outputs come from one record

The record is the plan plus what the app knows about it:

```ts
// apps/web/src/cp-workspace/instructions/instructionsRecord.ts
export interface InstructionsRecord {
  readonly plan: Plan;                     // readPlan(json): the boundary parse
  readonly cpRevision: string;             // projectCpRevision(document) when the run started
  readonly madeWith: { readonly engineVersion: number; readonly toolVersion: string; readonly moveSearch: boolean };
  readonly foldDraft: FoldDraft | { readonly refused: string };
  readonly built: readonly BuiltOutput[];  // what this record built, for the dialog to name
}
```

References cards. A pure adapter, `creasingCards.ts`, turns the plan's `CreasingPlan` into the cards the References pull already takes. Each card's text is the construction sentence plus its label. Turn-overs go in where the side changes. No second planner run happens, so the cards and the plan view cannot disagree.

Fold sequence. The mapping from `PlanOp` to `wire::Op` is in Rust (`sequence/fold_draft.rs`), because headings need face frames that TypeScript does not hold. Each op is applied through `Bridge::apply` in a scratch session, and the landed state is compared with the step's `after`. One mismatch refuses the whole draft, with the step number. A partial draft is never installed. The installed sequence is replayed by the Fold workspace, so its step words come from the landed crease (`landing`), not from the requested direction. No TypeScript code makes a fold-direction word from a `PlanOp`. A new `appendFoldSequence` adds the sequence without replacing the owner's sequences.

Diagram. The existing store-level pulls build one Diagram: the cards first, then the Fold steps, in plan order. One function, `draftText(step)`, is the only builder of step text that carries a label. A boundary test asserts that every plan step with an "Approximate" or "By eye" label gives Diagram text that contains the label. The PDF paints step text, so the label reaches the PDF with no file-format change.

If a pull path fires an existing analytics event, accept that and record it. Add no new event and no `track` call.

### 6. Freshness is derived, never stored

```ts
export type Freshness = 'fresh' | 'pattern-changed' | 'engine-changed';
export function instructionsFreshness(record: InstructionsRecord, cpRevision: string, build: SequenceCapabilities): Freshness;
```

`pattern-changed` when `projectCpRevision` of the live document differs from the record's. `engine-changed` when the build's engine version or tool version differs from `madeWith`. The banner names which one, and Make again is the action. The verbs still work on an out-of-date plan, and the banner says the outputs are for the pattern as it was.

### 7. State lives in modules, and the project saves the record

- The record lives in a per-`loadSerial` module store, after `referencesPlanCacheStore.ts`: install on load, read for save, subscribe from hooks. The workspace store gets no slice.
- The dialog's open state is a small zustand store, after the Layer order dialog store.
- The live run lives in a run registry module, after `cpExactSolveRuns.ts`.
- The project file saves `artifacts.instructions` with the record, following the `artifacts.references` rules. An older build ignores the key.

### 8. Tests

| Level | What | Where |
| --- | --- | --- |
| Rust, sequence | Sliced and one-call searches give byte-identical plans. Stop gives `stopped` and a plan from what was found. Without `move-search`, the kabuto plan is `collapse_only` or a base `move_by_move`. `form_of_choice` round-trips every listed choice. | `crates/oristudio-sequence/tests/` |
| Rust, fold-wasm | The session lists the kabuto's orders. `decide_layer_order` and `pick_layer_order` agree. The Fold draft of a stored plan replays to every `after`. A corrupted op refuses the whole draft. | `crates/oristudio-fold-wasm/tests/sequence.rs` |
| Script | The sequence crate's default features and the npm script's flag agree. | `scripts/` test beside `wasm-bridges.mjs` |
| TS, node | `readPlan` refuses a bad plan. `instructionsFreshness` gives all three values. `creasingCards` and `draftText` keep every label. The run driver drops an old `runId`, and Stop calls `stop` then `complete`. | beside each module |
| TS, jsdom | The dialog shows the status before the steps, the build notice when `moveSearch` is false, and the banner. Elements are found by role and name. | `InstructionsDialog.test.tsx` |
| End to end | `scripts/cp-instructions/make-instructions-e2e.mjs --from pdf` imports `kabuto-rgb.pdf` through Phase 5, runs Make instructions, builds the Diagram and exports the PDF. The pinned `pdfjs-dist` reads the PDF back, and every label in the plan must be in its text. A second pass starts the crane and presses Stop, and the plan must say `stopped`. `--from fold` starts from `tests/fixtures/flat-folder/kabuto.fold`. Headless only. | `scripts/cp-instructions/` |

## Rationale

### Problem

The sequencer is done and tested in Rust. Phase 4 must put it in the app with four gaps closed: no progress or Stop in a synchronous search, a Layer order dialog that answers with face pairs instead of a form, no adapter from `CreasingPlan` to cards, and no mapping from `PlanOp` to Fold ops. A second wasm module duplicates the engine. The design must work in both spec 8.3 modes.

### Shape

The plan JSON is the one truth. The app parses it once at the boundary (`readPlan`) and builds every view and output from the record. The landed crease, not the request, gives every fold-direction word, because the Fold workspace words its steps from the replay. A label is a fact of a precrease's construction in Rust, and one TypeScript function writes it into step text.

### Synthesis decision

Base: candidate 1 (Opus). The cross-judge scored it highest (26 of 30, against 24, 24 and 19) and found every claim it tested true. It is the only design that both refuses a mismatched Fold draft as a whole and reads the exported PDF back for the labels.

Grafts:

- From candidates 2 and 4: the resumable search, so Stop keeps what the search found. Candidate 1 used a progress callback and made Stop terminate the worker, which throws the search away. The search loop is small, so the change costs about the same as the callback. It also needs no shared memory, which a packaged Tauri build does not have (`lib/foldCancellation.ts`).
- From candidate 4: one import shared by the sequencer and the Layer order dialog (`open_read_fold`), with `choice_of` to name the form. Candidate 1 rebuilt the face matching beside the existing path.
- From candidate 2: `draftText` as the only builder of labelled text, the boundary test, and the script test that keeps the build's mode and the Cargo default in step.
- From candidate 3: a change of engine or tool version also makes a plan out of date.
- From candidates 2, 3 and 4: the plan view as a dialog. Candidate 1 chose a panel.
- From candidate 4: the record in a per-`loadSerial` module store, after the References artifact. Candidate 1 used a workspace store slice.

Rejected:

- `CreaseRef.landed` in the plan (candidate 2). A fold-direction word depends on which side faces the folder, and the Fold replay already words steps from the landing. A plan field is a second source.
- Mapping `PlanOp` in TypeScript (candidate 4). Headings need face frames that only Rust holds.
- Truncating a mismatched draft (candidate 2). A partial sequence reads as complete.
- Handing dialog relations straight to `decided_by` (candidate 3). The judge found that the relations are over the dialog's own faces and need the existing mapping.
- Extending the Layer order dialog's analytics surface value (candidate 4). The `surface` field is optional and only picks the dialog's wording, so the instructions request leaves it out.
- A new `oristudio-sequence-wasm` crate. It duplicates the engine.
- Saving the pick as sheet points (candidate 1). `Plan.order` already holds the choice, and freshness covers engine changes.

### Tradeoffs accepted

- The fold-wasm module grows by the sequencer's code. The size is measured and recorded.
- After the search, the plan is built in one call that only Cancel can end.
- The step sentences from Rust are English only. The rest of the dialog is translated.
- A label in Diagram step text can be deleted by the owner. The owner owns that document.

## Affected Areas

- `crates/oristudio-sequence`: `move-search` feature, resumable `Search`, `complete`, `StopReason::Stopped`, `FormSet::form_of_choice`
- `crates/oristudio-fold-wasm`: `src/sequence/` (session, capabilities, Fold draft), `io/imports.rs` (`open_read_fold`, `decide_layer_order`)
- `apps/web/package.json`: the fold-wasm build flag in move-by-move mode
- `apps/web/src/cp-workspace/instructions/`, `apps/web/src/workers/sequenceWorker.ts`, `apps/web/src/store/workspaceStore/sequenceRuntime.ts`, `apps/web/src/components/instructions/`
- `apps/web/src/commands/menuActions.ts`, `menus/menuDefinition.ts`, `lib/workspaceCapabilities.ts`, the Fold slice (`appendFoldSequence`), `lib/nativeProjectFile.ts`
- Locales: every new string in eight languages
- `scripts/cp-instructions/make-instructions-e2e.mjs`

## Checklist

- [x] Design (arena of four, cross-judge, synthesis)
- [x] 4A Rust: feature, resumable search, `complete`, `Stopped`, `form_of_choice`
- [x] 4A Rust: fold-wasm session, `open_read_fold`, `decide_layer_order`, Fold draft, capabilities, size recorded (`oristudio_fold_wasm_bg.wasm` 6,313,479 B raw and 2,441,484 B gzip -9 before the sequencer, 8,008,160 B and 2,983,862 B with it and `move-search`)
- [x] 4B Web: worker, runtime, run driver, record store, `readPlan`, freshness
- [x] 4B Web: dialog, action catalog, hooks, menu wiring, project file, locales
- [x] 4B Web: cards adapter, `draftText`, `appendFoldSequence`, Diagram assembly
- [x] 4C The session reads Edit's FOLD export in Edit's frame: `read_fold` reads FOLD y up, Edit's kernel y down, so the session imports its segments as the kernel's model space and puts its `F` lines on the sheet the import places them on. An asymmetric pattern's precrease lines lie on Edit's creases, and every order the Layer order dialog reaches picks a listed form
- [x] 4C The worker's adapter over the wasm session, with the Fold draft's paper and choices carried into the Fold sequence
- [x] Guided-collapse-only build (plan row 44): the fold wasm without `move-search`, 7,856,099 B raw and 2,926,858 B gzip -9
- [x] End to end, headless, on the guided-collapse-only build (`scripts/cp-instructions/make-instructions-e2e.mjs`): kabuto from its FOLD file and from `kabuto-rgb.pdf` through import, review and Continue (`collapse_only`, 19 steps, a Diagram of 15 entries, a 2-page PDF); `r069-s07` with 5 By eye labels, all 5 in the PDF; and the Cancel pass on benchmark 232 (413 steps), which leaves the record as it was and ends the sequence worker. Stop cannot be reached in this build, because no search runs
- [x] Wording (f0a9c2c74): one step numbering per output (`instructionSteps.ts`, a never-lie test over every output and fixture), pinch and mirror-crease words, a parity test that pins the TypeScript port to the crate's sentences, no search wording in a build without it
- [x] Guided collapse step (0c8d092b7): the working order carried in the plan and shown as a numbered References card with the spec's sentence, the sharpen groups, and the finished model front and back
- [x] Precrease extents (4858d28d4, plan row 46): each precrease is replayed as much as its words say, so every sighted point lies on creased paper
