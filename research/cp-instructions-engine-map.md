# Engine map for `crates/oristudio-sequence`

Read-only survey of the engines the sequencer sits on. Every claim cites `path:line` from the repository root. Nothing was built or run. "Unconfirmed" marks anything read but not exercised. Design: `docs/specs/2026-12-22-crease-pattern-instructions-design.md` (sections 5, 6, 9).

Short names. FOLD = `crates/oristudio-fold`. LO = `crates/oristudio-layer-order`. GEO = `crates/oristudio-geometry`. WASM = `crates/oristudio-fold-wasm`. PRE = `crates/oristudio-precrease`.

## 1. The state type

`State` is immutable and validated. `State::make` is its only constructor (`FOLD/src/state/mod.rs:120`); `State::flat` builds the blank sheet through it (`:173`).

```rust
pub struct StateParts {                      // state/mod.rs:44
    pub sheet: Sheet,                        // convex outline, unit frame, longer side 1
    pub vertices: Vec<[f64;2]>,              // sheet coords; VertexId = index
    pub creases: Vec<Crease>,
    pub faces: Vec<Face>,
    pub root: FaceId, pub root_isometry: Isometry,
    pub order: LayerOrder,                   // absolute, model frame
    pub view: View, pub step: u32,
    pub marks: Vec<CreaseMark>,              // partial creases, beside the face graph
}
pub struct State { parts: StateParts, derived: Arc<Derived> }       // :112
impl State {
  pub fn make(parts: StateParts) -> Result<State, FoldRefusal>      // :120
  pub fn flat(sheet: Sheet, start: StartSide) -> Result<State, FoldRefusal>   // :173
  pub fn parts(&self)->&StateParts  pub fn sheet/vertices/creases/faces/order/view/step/root  // :233-273
  pub fn face_image(&self, FaceId)->Option<&[[f64;2]]>   // folded polygon, model frame, CCW   :315
  pub fn isometry(&self, FaceId)->Option<Isometry>       // sheet -> model frame                :309
  pub fn front_up(&self, FaceId)->Option<bool>           // :321
  pub fn above(&self, f, g)->Option<bool>                // model frame; None if no overlap     :332
  pub fn seen_above(&self, f, g)->Option<bool>           // through the view                   :337
  pub fn face_at(&self, [f64;2])->Option<FaceId>         // by SHEET point                      :348
  pub fn stack_at(&self, [f64;2])->Option<Vec<FaceId>>   // by MODEL point, top first          :361
  pub fn crease_at(&self, [f64;2])->Option<&Crease>      // by sheet point                      :366
  pub fn crease_line(&self, EdgeId)->Option<Line>        // model-frame line of a crease        :372
  pub fn check_full(&self)->CheckReport                  // re-check order from scratch         :292
}
```

Parts (`FOLD/src/pattern.rs`):

```rust
pub struct VertexId(pub u32);  pub struct EdgeId(pub u32);         // :32, :49
pub use oristudio_layer_order::{FaceId, Letter};                   // :26;  Letter { Mountain, Valley }  LO/src/view.rs:60
pub enum CreaseKind { Border, Folded(Letter), Flat(Letter) }       // :60  Flat = precrease / unfolded, remembers a letter
pub struct Crease { id: EdgeId, vertices: [VertexId;2], kind: CreaseKind, made_at: u32 }   // :86
pub struct Face { id: FaceId, ring: Vec<VertexId> /*CCW sheet*/, parent: Option<FaceId>, born: u32 }  // :97
```

- Letters are front-relative: a folded crease is V iff its front-up face lies below. Turning over changes no letter (`FOLD/src/pattern.rs:17-22`, `lib.rs:72-81`).
- Ids only grow and are never reused; a split crease's halves get new ids (`pattern.rs:4-15`). Never key on ids across states.
- Order: `LayerOrder` is a pairwise map `FacePair -> Option<bool>` over overlapping faces (`LO/src/order.rs:96`). `Some(true)` means the lower-id face is above; `None` is "undetermined". `above(f,g)` is `order.rs:140`. Faces cap `MAX_FACES = 4096` (`LO/src/view.rs:30`); stacking cap `MAX_STACKED_TRIPLES = 12_000_000` (`LO/src/problem.rs:235`).
- View (`FOLD/src/view.rs:49`): `View { flipped: bool, rotation: f64 }`. `View::starting(StartSide)` `:60`; `turned_over()` `:90`; `rotated(angle)` `:99`; `seen_above` `:84`. It never touches the model frame, order or letters.
- Validation (gate) order, `FOLD/src/state/gate.rs:1-33`: structure; convex CCW faces covering the sheet; isometries from root (residual <= TOL); hinge consistency; folded image; stacking cap; order through the LO checker. Refusal type `FoldRefusal` (`FOLD/src/refusal.rs:40`), `code()` `:463`.
- Mutation-free derivations: `with_view` (crate-private) shares `derived` (`state/mod.rs:205`).

Features (`FOLD/Cargo.toml:41-45`):

| Feature | Gates |
| --- | --- |
| default | everything below except the two features. `import`, `collapse`, `complete`, `compound`, `scene`, `summary`, `landmarks`, `axioms`, `anchored`, `reversal`, `witness` are all ungated (`lib.rs:83-122`). |
| `kernel` | `oristudio-cp`, `treemaker-fold`, `serde_json`: `kernel` (State <-> CP model), `fold_file` (FOLD export of a path), `spatial` (3D states), `steer` (Layer order dialog engine), `ImportedSpatial`/`Ordered3d`, `restore` (3D return) (`lib.rs:93-117`, `:124-139`, `:203-204`). Without it a pattern with a crease folded short of flat is refused `FoldsIn3d` (`import/mod.rs:213-216`, `:926-928`). |
| `random-sequences` | `oristudio_fold::random`: seeded `Rng`, random `sheet`, `plain_fold`, `folded`, `reverse_fold`, `crimp_fold`, `tuck_fold`, `squash` proposers (`random.rs:40-503`). Test support. |

`FOLD_ENGINE_VERSION: u32 = 9` (`lib.rs:227`): record it in plan output.

## 2. Import: CP to a folded state

The engine takes plain segments, not files (`FOLD/src/import/mod.rs:31-32`).

```rust
pub struct CreasePatternInput { pub space: ImportSpace, pub segments: Vec<ImportSegment> }   // :173
pub enum ImportSpace { Sheet /*y-up, FOLD*/, Model /*Oriedita y-down*/ }                     // :122
pub struct ImportSegment { pub from:[f64;2], pub to:[f64;2], #[serde(flatten)] pub kind: ImportKind }  // :164
pub enum ImportKind { Border, Mountain, Valley,
   Folded{letter,magnitude:u32}, Unassigned{hint:Option<Letter>}, CreaseMark{letter}, Aux }  // :132
pub enum ImportTarget<'a> { Empty{start:StartSide}, After(&'a State), Holding{after,held}, AfterSpatial{..} } // :325
```

- `Unassigned{hint:None}` is a folded crease whose letter the completion decides (`:9-13`). `Unassigned{hint:Some(x)}` is a flat precrease remembering x. `Aux` is a guide, never a crease (`:159-161`).
- Any placement, rotation and scale: the border fixes the sheet (`:118-119`). Rectangle onto rectangle, polygons by corners (`:34-44`).

Pipeline to a folded state (all in `FOLD/src/import/mod.rs`):

```rust
ImportedPattern::new(&CreasePatternInput, ImportTarget) -> Result<ImportedPattern, ImportRefusal>   // :907
  .summary() -> &ImportSummary { faces, mountains, valleys, precreases, unknown_letters, guides, .. }  // :1173, :725
  .complete(&CompletionLimits) -> Result<Completions, ImportRefusal>                                 // :1258
  .complete_with(&[FixedPair], &CompletionLimits) -> same                                            // :1263
  .state(LayerOrder) -> Result<State, ImportRefusal>                                                 // :1285
  .replay(&WitnessOrder, &CompletionLimits) -> Result<State, Broken>                                 // :1293
  .decided_by(&[FixedPair], &CompletionLimits) -> Result<State, ImportRefusal>  // unique order only  :1373
  .rotate_view(f64) / .turn_over_view()                                                              // :1213, :1224
Imported::new(..) -> Result<Imported, ImportRefusal>   // Flat(Box<ImportedPattern>) | Spatial       :803, :817
starting_sheet(&CreasePatternInput) -> Result<Result<SheetShape,FoldRefusal>, ImportRefusal>         // :775
CreasePatternInput::of_state(&State) -> CreasePatternInput   // a state's own CP back as input        :260
```

**Layer orders: completion and alternatives** (`FOLD/src/complete.rs`).

- Completion runs Flat-Folder's search (`treemaker_flatfold::complete_layer_order`, `complete.rs:1-5`; `treemaker-flatfold/src/completion.rs:300`) over a constraint problem the engine builds from the state's own geometry. The count is "a true n of m" (`:24-32`).
- The letters seed the search: `letter_seeds(&FoldedView)` (`:411`). `ImportedPattern::complete` adds them itself (`import/mod.rs:1263-1273`).
- The result is per independent component, not a flat list:

```rust
pub struct Completions { variables, forced, components: Vec<ComponentChoices>, nodes }          // :265
pub struct ComponentChoices { pairs: Vec<FacePair>, orders: Vec<Vec<bool>>, truncated: bool }   // :217
impl Completions {
  fn components(&self)->&[ComponentChoices]       // :277
  fn count(&self)->ChoiceCount {orders:u64, exact:bool}   // product of component sizes, saturating   :282
  fn is_unique(&self)->bool                       // :299
  fn order(&self, choice:&[usize])->Option<LayerOrder>    // one index per component    :345
  fn picks(&self, cap:usize)->(Vec<Vec<usize>>, bool)     // first `cap` choices, first component slowest, + "more"  :358
  fn choice_of(&self, &LayerOrder)->Option<Vec<usize>>    // :382
  fn forced_pairs / chosen_pairs / nodes                  // :314, :326, :308
}
```

- **Indexing.** An order is a vector `choice[k]` = index into `components[k].orders`. Enumeration order is the search's order, `picks(16)` is the spec's "first 16 orders". Whether that order is stable across runs, builds or wasm vs native is unconfirmed: no test found pins it (only `picks` callers: `tests/steer_session.rs:320`, `src/collapse.rs:1393`, compound code).
- **Caps.** `CompletionLimits { per_component: usize (default 1000), max_nodes: Option<u64> (default 200_000), deadline: Option<Deadline{now_ms: fn()->f64, at_ms}> }` (`complete.rs:94-134`). Past `per_component` a component reports `truncated` and `ChoiceCount.exact == false` (`:217-246`). Past the node budget or deadline: `ImportRefusal::BudgetExceeded{limit,nodes}` (`import/mod.rs:588`, `:1403`). `ChoiceCount` serialises saturated at 2^53-1 (`complete.rs:248-261`).
- **No order.** `complete` returns `Err`: `ImportRefusal::NoOrder{refusal: CompletionRefusal, points}` (`import/mod.rs:582`, mapped at `:1392-1408`). Causes (`complete.rs:156-175`): `Conflict{family,faces,traced}`, `NoOrder{faces}`, `AmbiguousOverlap`, `FixedContradictory`, `FixedNotOverlapping`, `BudgetExceeded`, `InvalidProblem`. Other refusals before that: `NotFlatFoldable{points,refusal}` `:572`, `TooManyFaces` `:554`, `StackedTooDeep` `:562`, `OrderOpen{orders}` `:592` (from `decided_by`), `FoldsIn3d`. `ImportRefusal::code()` `:645`.
- Zero components means unique: `count()` is 1 (empty product) and `order(&[])` works (`tests/crane.rs:208`).
- A distinct, kernel-only enumeration also exists for the Layer order dialog: `steer::Solutions` counts pictures from front and back plus orders (`FOLD/src/steer/solutions.rs:1-60`, `:211`). Kabuto is 9 orders, 9 front pictures, 1 back (`WASM/tests/layer_session.rs:1254`). The doc claims import's own chooser lists exactly those orders (`WASM/tests/import_layer_order.rs:10-12`).

**From a `.fold` file to `CreasePatternInput`.** The engine does not read FOLD.

- Product path: `oristudio_cp::io::fold::import_fold_file_document_json` -> `CreasePatternModel` -> `WASM/src/io/kernel.rs:78 input_of_model` (Model space, y-down; colour map `:96-118`: Black0 border, Red1 M, Blue2 V, None unassigned with hint, Cyan3/F a `CreaseMark`, other colours aux). `load(CpFormat, &[u8])` is `kernel.rs:57`.
- Test-only shortcut: `FOLD/tests/beloch/mod.rs:216 pattern(&serde_json::Value) -> Result<CreasePatternInput,String>` reads `vertices_coords`, `edges_vertices`, `edges_assignment` directly (B, M, V, F->Unassigned{hint:Valley}, U->Unassigned{None}, J->Aux; `kind` at `:199-212`). Sheet space, no kernel.
- PRE has its own reader: `PRE/src/fixture_io.rs:50 fold_to_segments(&Value) -> LoadedCp{segments:Vec<f64>, colors:Vec<i32>}`.
- WASM is `crate-type = ["cdylib","rlib"]` and links wasm-bindgen (`WASM/Cargo.toml:33`, `:57`). Native tests use it (`#![cfg(not(target_arch="wasm32"))]`), so a native dependency is possible but heavy. Decision for the builder: copy the 20-line mapping, or move `input_of_model` into FOLD behind `kernel`.

Example, kabuto to a state (pattern from `FOLD/tests/crane.rs:109-190`, `tests/import.rs:100-120`):

```rust
let p = ImportedPattern::new(&input, ImportTarget::Empty{start:StartSide::Front})?;
let c = p.complete(&CompletionLimits::default())?;
let (picks, _more) = c.picks(16);
for pick in picks { let s = p.state(c.order(&pick).unwrap())?; /* a State per candidate order */ }
```

## 3. Forward moves

All moves are `&State -> Result<..>`; they never mutate. Lines are `oristudio_geometry::Line{n:[f64;2] unit, d}` in the **parent's model frame** (`GEO/src/line.rs:21`; ctor `Line::new` `:31`, `from_points` `:53`, `from_point_direction` `:59`, `approx_eq` `:180`). Flaps and layers are named by **sheet points**, never face ids (`FOLD/src/fold/mod.rs:26-28`). Direction is "as the viewer sees it" and resolved against the parent's view (`view.rs:79`).

Shared types:
- `Seed { All, Depth{at:Point, layers:usize}, Flaps{at:Vec<Point>} }` (`fold/mod.rs:67`); `Side { Positive, Negative }` (`refusal.rs:648`, side of `n.p > d` that moves); `Direction { Valley, Mountain }` (`view.rs:22`).
- Refusal (plain fold and analyses): `Refused { refusal: FoldRefusal, fixes: Vec<Fix> }` (`refusal.rs:727`). `Fix` (`:689`) includes `OppositeDirection`, `PickFlap`, `IncludeFlaps`, `UseLine{line,side}`, `OtherKind`, `TuckTarget`, `UseEmergent`, `OtherSink`, `PrecreaseFirst`. `FoldRefusal::code() -> &'static str` (`:463`).
- Refusal (compound): `CompoundRefused::{Refused(Refused), Broken(Broken)}` (`compound/mod.rs:196`). `Broken` means a stored choice no longer resolves.
- Every compound move returns an *outcome* enum, not a `State`. `Landed(Box<..Folded>)` is the plain success. `ChooseOrder(Box<..Choice>)` means several orders fit: `choice.completions()`, `.count()`, `.pick(&[usize])`. Reverse, crimp and sink may also return `ChooseOpening` or `ChoosePocket` (analysis only). Replay of stored choices goes through the `*Choices` args. Each `*_within` variant takes `&CompletionLimits`; the plain name uses `default()`.
- Every landed report carries the move's crease changes: `CompoundReport { moving, blocks, created, unfolded, refolded: Vec<Refold>, reversed: Vec<EdgeId>, split }` (`compound/mod.rs:169`). The plain fold's `FoldReport` has `created, unfolded, refolded, moving_faces, split` (`fold/mod.rs:193`). `Refold { edge, remembered, letter }` (`fold/apply.rs:58`).

| Move | Request (cite) | Call | Returns |
| --- | --- | --- | --- |
| valley/mountain | `PlainFold{line,side,direction,seed,placement,closure}`, `PlainFold::new(line,side,dir)` (`fold/mod.rs:105,121`) | `State::fold(&self,&PlainFold)` (`:229`) | `Result<Folded{state,report,extent},Refused>` (`:210`) |
| plain, preview | same | `analyse_fold` (`:221`) | `FoldAnalysis{line,side,snap,flaps,picked,added,moving}` (`:174`) |
| through some layers | `Seed::Depth{at,layers}` (top n at a sheet point) or `Seed::Flaps{at}` | via `PlainFold.seed` | same; `ClosurePolicy::{Include,Refuse}` (`:95`) controls flaps dragged along |
| tuck placement | `Placement::{OnTop,Over{at},Under{at}}` (`:81`) | via `PlainFold.placement` | same |
| unfold | **no function**. A plain fold along `crease_line(id)` of a folded crease with `Seed::Flaps{at:[flap point]}` (`state/mod.rs:372`; `tests/golden.rs:195-212`, `summary.rs` test "unfolding it again") | `fold` | `report.unfolded` lists the creases that went flat |
| refold | plain fold along a Flat crease's line | `fold` | `report.refolded: Vec<Refold>` |
| precrease | same `PlainFold` | `State::precrease` (`:237`); partial: `precrease_extent(&PlainFold,&Extent)` (`fold/partial.rs:61`, `Extent::{Whole,Segment{from,to},Pinch{at,length}}` `crease_marks.rs:89`); chosen layers: `precrease_chosen` (`fold/chosen.rs:99`) | `Folded`; creases land `Flat`; partial ones land `CreaseMark` in `state.crease_marks()` (`crease_marks.rs:128`) |
| turn over / rotate | none | `State::turn_over()` (`:243`), `turn_over_about(TurnAxis)` (`turn.rs:27`), `rotate(f64)` (`:248`) | `State` (not a `Result`), view only, `step+1` |
| return to earlier pose | states | `restore_pose(current,target,history)` (`reversal.rs:204`) | `Result<Returned,ReturnRefusal>` |
| inside / outside reverse | `ReverseFold{line,side,anchor:Seed,kind:ReverseKind{Inside,Outside}}` (`compound/reverse.rs:103`); stored `ReverseChoices{openings,order}` (`:186`) | `reverse_fold(&op,&choices)` (`:360`); `reverse_kinds` (`:334`) lists the kinds that land; `analyse_reverse` (`:325`) | `Result<ReverseOutcome{Landed,ChooseOpening,ChooseOrder},CompoundRefused>` (`:253`); report has `openings`, `whole`, `motion`, `stored` |
| squash | `Squash{flap:Point /*top layer*/, target:Option<Point>, direction, hinge:Option<Line>, opening:Option<usize>}` (`compound/squash.rs:106`) | `squash(&op,&VertexChoices)` (`:265`); `analyse_squash` (`:233`) | `Result<VertexOutcome{Landed,ChooseOrder},CompoundRefused>` (`vertex.rs:155`); refusal reason `NoFlap` (`squash.rs:132`) |
| petal | `PetalFold{hinge:PetalHinge{Crease{line}|Points{from,to}}, petal:Point, direction}` (`compound/petal.rs:123,91`) | `petal_fold` (`:275`); `analyse_petal` (`:251`) | `VertexOutcome`; precreased H and kite creases are used, missing ones are scored |
| rabbit ear | `RabbitEar{corners:[Point;3], emergent:Point, layers:Seed, stayer:Point, direction}` (`compound/rabbit.rs:35`) | `rabbit_ear` (`:105`); `analyse_rabbit_ear` | `VertexOutcome` |
| swivel | `Swivel{vertex,toward:[Point;3],emergent,layers,stayer,direction}` (`compound/swivel.rs:137`); by edge `SwivelByEdge{pivot,edge,target:Line,layers,ridge,direction,fold,kind}` (`:222`); also `SwivelValleyMountain{valley:Line,mountain:Line,kind,..}` (`swivel_valley_mountain.rs:144`), `SwivelPair{swivels:[..;2]}` (`swivel_pair.rs:67`) | `swivel` (`:193`), `swivel_by_edge` (`:895`), `swivel_valley_mountain` (`:1301`), `swivel_pair` (`:400`) | `VertexOutcome` |
| crimp | `CrimpFold{first:Line,second:Line,side,anchor:Seed,kind:ReverseKind}` (`compound/crimp.rs:69`) | `crimp_fold(&op,&ReverseChoices)` (`:396`) | `CrimpOutcome{Landed,ChooseOpening,ChooseOrder}` (`:170`) |
| tuck | `TuckFold{line,side,direction,seed,target:Point,additional_targets}` (`compound/tuck.rs:116`) | `tuck_fold(&op,&TuckChoices)` (`:1361`) | `TuckOutcome{Landed,ChooseOrder}` (`:225`) |
| sinks | `SinkFold{line,side,anchor:Seed,kind:SinkKind{Open,Closed}}` (`compound/sink.rs:112,94`), `Unsink{line,side,anchor}` (`:125`) | `sink(&op,&SinkChoices)` (`:320`), `unsink` (`:408`) | `SinkOutcome{Landed,ChoosePocket,ChooseOrder}` (`:300`) |

Named-reference fold lines (spec 6.5):
- `AnchoredFold{line:FoldLine,toward:Option<Point>,direction,seed,placement,closure}` (`FOLD/src/anchored.rs:71`) with `FoldLine::{Axiom{axiom,root:Line}, Crease{segment:SheetSegment}, Free{a,b}}` (`:48`).
- `State::fold_anchored(&AnchoredFold) -> Result<Folded, AnchoredRefused>` (`:277`), `precrease_anchored` (`:282`), `precrease_anchored_extent` (`:290`), `precrease_anchored_chosen` (`:314`), `resolve_anchored` (`:211`) to the plain fold it names. `AnchoredRefused::{Line(LineRefusal),Fold{refused,remedies}}` (`:164`).
- Compound moves take model-frame lines or sheet points, not anchors. Resolving a landmark or axiom to a `Line` first is the sequencer's job.

Other useful queries: `State::cross_section(&Line,Side)` (`fold/section.rs:356`), `depth_choices(&PlainFold,at)` (`:377`) gives the distinct "top 1, 2, .. layers" moving sets at a point, `fold_action` (`fold/action.rs:135`).

## 4. `collapse`

`FOLD/src/collapse.rs`. It is Import CP of the state's own crease pattern with chosen letters changed, imported *after* the parent (`:35-40`).

```rust
pub struct CollapseNamed { creases: Vec<CollapseCrease>, new_creases: Vec<CollapseNewCrease>, new_marks: Vec<CollapseNewMark> }  // :282
pub struct CollapseCrease { a:Point, b:Point, to:CollapseTo{Mountain,Valley,Open}, angle:Option<f64> }                           // :174, :148
pub struct CollapseNewCrease { a, b, to:Letter, angle }  pub struct CollapseNewMark { a, b, letter }                            // :191, :271
CollapseNamed::existing(&[CollapseCrease])                                                                                      // :290
derive(&State,&CollapseNamed) -> Result<CollapseDerived,CollapseRefusal>                                                         // :538
Collapsing::new(&State,&CollapseNamed) -> Result<Collapsing,CollapseError>                                                       // :628
Collapsing::holding(&State,&CollapseNamed,CollapseHold) -> same     // Root | At(Point) | MostPaper            // :635, :414
  .flat() -> Option<&ImportedPattern>   .replay(&WitnessOrder,&CompletionLimits)  .held()  .pieces(&State)                      // :747, :821, :759, :769
collapse(parent,&named,held_at:Option<Point>,&WitnessOrder,&CompletionLimits)
   -> Result<Result<CollapseLanded,Broken>,CollapseError>        // CollapseLanded::{Flat(State),Spatial}  // :837, :590
```

- A "crease change" is a sheet *stretch* (two end points), not an edge id (`:11-17`, `:174`). It must be covered end to end by the parent's creases or marks, or `collapse_crease_missing` (`:61-70`). "Open" leaves the crease flat, remembering its letter. Setting a letter reverses or restores. A stretch may end inside a crease and cut it there (`:64-67`).
- Output: a `Collapsing` holding an `ImportedPattern`. Using it exactly like import: `.flat().unwrap().complete(&limits)` then `.state(order)`. The free `collapse()` is *replay only*: it needs a stored `WitnessOrder` and returns `Err(Broken)` unless that decides exactly one order. For search use `Collapsing` plus `complete`.
- Checks before importing: every inside vertex must satisfy Maekawa and Kawasaki, or a lone ending crease (`VertexRule::{Ends,Maekawa,Kawasaki}` `:314`; refusal `collapse_not_flat_at_vertex`, `:330`; rule text `:89`).
- The layer order is **re-completed**, not carried: the derived state's order is the import's n of m (`:39`). Face ids are renumbered by the new arrangement; creases the Collapse leaves keep `made_at` (`:107`).
- Today's use: the Fold workspace's Collapse step (bridge `WASM/src/io/collapse.rs`; `Op::Collapse` `WASM/src/wire.rs:124`). 3D angles (`angle`) make it a spatial state (kernel only).

## 5. `CreaseDiff`

`FOLD/src/summary.rs`.

```rust
pub struct CreaseDiff { added: Vec<EdgeId>, reversed: Vec<EdgeId>, unfolded: Vec<EdgeId>, refolded: Vec<Refold>, marks_added: usize }  // :42
impl State { pub fn crease_diff(&self, child:&State)->CreaseDiff  pub fn crease_counts(&self)->CreaseCounts{mountain,valley,flat} }  // :108, :102
pub struct StepSummary { counts, diff, layers: Option<usize> }  StepSummary::new(parent,child,layers)   // :69, :79
Folded::summary(&self,&State)->Result<StepSummary,Refused>   // :179 (also ReverseFolded::summary, SinkFolded::summary)
```

- Matching is by **geometry**: each child crease is matched to a parent crease through its midpoint (`crease_at`), because split halves get new ids (`:15-17`, `:131-160`). The lists hold the *child's* edge ids.
- `added` = no parent crease at that midpoint; `reversed` = letter changed while staying folded (or flat to flat); `unfolded` = folded to flat; `refolded` = flat to folded, with the remembered letter (`:131-160`).
- Sheet-space only. It says nothing about faces, vertices or which layers moved. For layers use `report.moving`/`blocks` from the move's own report.

## 6. `canonical_keys`

`WASM/src/canonical.rs:54`, `pub fn canonical_keys(state:&State)->Vec<String>` (unsorted). Keys, numbers quantised `round(x*1e9)` (`nanos`, `:226`):

| Key | Content |
| --- | --- |
| `s:` | sheet outline points |
| `c:a;b:K` | per crease: sheet end points sorted, K = `B`,`M`,`V`,`Fm`,`Fv`. **Flat creases are included** (`crease_key`, `:184`) |
| `m:` | crease marks |
| `o:wf\|wg:±` | per overlapping face pair: witnesses = face centroids in sheet space, smaller first; sign is FOLD faceOrders (root-independent) |
| `v:` | linear part of view transform after the isometry of the face with the smallest witness: flip and rotation |

Ignores: all ids, `made_at`, `step`, root, face lineage, `Undetermined` pairs (`pairs()` yields them but the sign becomes `?`, `:81-86`). Search equality as in the spec needs `v:` and `Fm`/`Fv` dropped (filter by prefix) or a parameterised variant.

Dependencies of the flat part: only `oristudio_fold::{Crease,CreaseKind,FaceId,Letter,State,Face,CreaseMark}` and `oristudio_geometry::convex::centroid` (`:48-49`, `witnesses` `:214`). No wasm types. It can move verbatim into FOLD with no feature. `spatial_canonical_keys` (`:110`) needs `SpatialState` (`kernel` feature) and `SpatialState::plane_view_of` / `.pose`, not wasm-only either. Callers: `Bridge::canonical_keys` (`WASM/src/bridge.rs:662`) feeds the fs1 fingerprint (digest taken in TypeScript, `lib/keyDigest`), plus `WASM/tests/*.rs`. Moving must keep the strings byte-identical (fs1 digests, `canonical.rs:1-7`).

## 7. Landmarks, axioms, anchors

- `State::landmarks(&self, marks:&[Point]) -> Landmarks` (`landmarks.rs:246`): `{points: Vec<PointLandmark>, lines: Vec<LineLandmark>, segments: Vec<SegmentLandmark>, crease_marks}` (`:196`). Points are vertex images, crossings of segments, marks, mark ends. Each keeps **every source** with the sheet point that names it (`PointSource.sheet`, `:173`) and `visible` as seen from the current view (`:184`). Segments are raw edges, bends (folded creases) and flat creases (`SegmentKind`, `:91`); `SegmentLandmark{edge,kind,sheet:SheetSegment,at:[Point;2],line,visible}` (`:102`). Midpoints are not landmarks (`:31-32`).
- Queries: `point_at(model pt)` `:208`, `line_of(&Line)` `:218`, `existing_crease(at,radius)` `:226`; `State::top_visible_at(model pt)->(FaceId,sheet pt)` `:254`.
- Visibility probes a tenth of `MIN_FEATURE` inside each face (`:84-86`); parts shorter than half `MIN_FEATURE` do not count (`:47`).
- `Axiom { O1{p,q}, O2{p,q}, O3{m1,m2}, O4{p,m}, O5{pivot,p,m1}, O6{p1,m1,p2,m2}, O7{p,m1,m2} }`, inputs are sheet points and `SheetSegment{a,b}` (`axioms.rs:101`, `anchor.rs:31`). "Fold the edge to the centre line" is `O3{m1: edge, m2: centre crease}` where the centre must exist as a crease/mark segment.
- `State::axiom_candidates(&Axiom)->Result<Vec<AxiomCandidate{root:u8,line:Line,side:Option<Side>}>,LineRefusal>` (`axioms.rs:261`). `axiom_roots` (`:268`) lists without the O3 run check. `axiom_root(&Axiom,&Line)` replays by nearest line (`:284`). Roots are filtered by the folded silhouette (paper must exist there), so only folds that work on the *current* folded form appear (`:12-18`).
- O3 is offered only when the fold lays one edge's **run** on the other's by at least `MIN_FEATURE` (`:46-56`). Candidates are ordered by how close the carried feature lands to the picked piece (`:58-64`).
- A resolved candidate's `side` is the moving side when implied; `toward` overrides (`anchored.rs:17-24`). A step then checks the movers actually move (`check_resolved_movers`, `anchored.rs:376`).
- Sliver refusals come with `SliverRemedy` lines (`remedy.rs`, `anchored.rs:164`).
- Not found: any function that, given a *target line*, returns "the cheapest axiom reference that produces it". `PRE` does that on a flat sheet (section 9). Inverse search on a folded state would be new code; the pieces are `landmarks()` (inputs) plus `axiom_candidates()` (forward), scanned for a candidate whose line `approx_eq`s the target.

## 8. Rendering a folded state

- **No Rust SVG or PNG painter for a Fold state.** Searched `*svg*`, `fn .*svg` across `crates`: only `oristudio-pdf` (consumes SVG pages from TS, `PDF/src/lib.rs:4-6`), the inspector and a TreeMaker example. The painter is TypeScript: `apps/web/src/lib/paper/paperSvg.ts:133 paperSceneToSvg(scene, style, page, measure)`.
- Data for a Rust painter exists: `State::scene() -> FoldScene` (`FOLD/src/scene.rs:333`; `FoldScene` `:119`), ungated by feature. It is a superset of the kernel's folded paper scene schema 3 that the TS painters already take (`:1-6`). Fields:
  - `faces: Vec<SceneFace{outline:Vec<ScenePoint>, points, front_up, edges:Vec<SceneFaceEdge{from,to,kind:Border|Fold|Flat}>}>` in face-id order (`:186-206`);
  - `subfaces: Vec<SceneSubface{polygon, faces_top_to_bottom}>`: overlay cells with the stack as the viewer sees it, top first (`:228`);
  - `creases` in sheet coords with letter and `made_at` (`:247`), `view_transform`, `face_transforms`, `flipped`.
  Everything except `sheet_points`/`creases` is already in the view frame, so for the **back** view call `state.turn_over().scene()` (`fold/mod.rs:243`) and paint again (a turned-over scene is mirrored, stacks reversed, `scene.rs:30-38`).
- Nearest alternative without `FoldScene`: `face_image(id)` plus `front_up`, painted in `stack_at`-consistent order. `FoldScene.subfaces` is simpler: no painter's-algorithm ordering needed, one polygon per cell with its top face.

## 9. `oristudio-precrease`

Spec 6.5 route. Public entry (`PRE/src/lib.rs:105-141`, `PRE/src/planner.rs`).

- Two inputs. (a) A whole CP: `components::analyze(segments:&[f64] /*x1,y1,x2,y2.. model space y-down*/, colors:&[i32] /*0 border, 1 M, 2 V, 3 aux, <0 unassigned*/, paper_fallback:Option<[f64;4]>) -> Result<SheetAnalysis, PrecreaseError>` (`components.rs:216`), then `Planner::new(&Component, PlannerOptions)` (`planner.rs:563`). (b) **Bare lines on one sheet**: `Planner::from_lines(sheet: Sheet, lines:&[Line], opts) -> Planner` (`:706`), treated as exact, never grid-pleated (`:704-706`). Route (b) matches "group 2 only". Its `Sheet` is **GEO's** `Sheet{width,height}` unit frame (`GEO/src/sheet.rs:15`), not FOLD's polygon `Sheet`. Unit frame y-up, longer side 1 on both sides, so coordinates line up (`PRE/src/lib.rs:79-84`; `FOLD/lib.rs:76`).
- Run: `planner.plan_without_reference_finder() -> Result<Status,PrecreaseError>` (`:1043`), then `planner.sequence(landmarks_first: bool) -> Sequence` (`:1238`). See surprises: this runs *without* ReferenceFinder.
- Output `Sequence{status:Status, certification, sheet, grid, steps:Vec<Step>, groups, totals, findings, points:Vec<PointEntry>, lines:Vec<LineEntry>, exactness, diagnostics}` (`sequence.rs:550`). `Status::{Complete,PartialUnsolved,PartialOffLattice,RefusedSheet,InvalidInput}` (`:455`). `Step` (`sequence.rs:232`): `id, kind:StepKind{Cp,Aux,Press,Grid}, line:Line, segment, extent:Extent{Full|Pinches{spans}}, witnesses:Vec<Witness>, chosen:Option<usize>, direction, side, exact:bool, approximation:Option<f64>, err, hard, visible, marks_exist, missing_marks, press, pressed_on, made, card, twin, ways, grid`. `Witness{axiom:u8, inputs:Vec<Ref>, root, who_moves, hard, visible, skinny, ..}` (`predicates.rs:96`), `Ref::{Edge{id,side}, Corner{id,corner}, Line{id}, Point{id}}` (`:55`), ids resolve through `sequence.points`/`sequence.lines`. Helper creases are `Aux` steps, pinches are `Extent::Pinches`, "press" is a refold to make a reference mark. `Sequence::witness_in(&State, &Witness)` maps a witness onto a replay state (`sequence.rs:576`).
- Options: `PlannerOptions{point_cap, stuck, stuck_budget_ms 4 s, total_budget_ms, prefer_*, precrease_grid:GridMode, reach_references, allow_dangling_folds, merge_symmetric_steps, sequence_budget_ms, approximate_lines_cap (default 24), clock}` (`planner.rs:42-105`, `:119`); `PlannerOptionsJson::from_json` (`:185`). Clock is injectable (`PRE/src/clock.rs`), because `Instant` panics on wasm.
- `src/exactness.rs`: the probe, not a planner. `probe(&Component) -> Result<Exactness,PrecreaseError>` (`:663`) and `snap(&Component) -> Result<SnappedComponent,..>` (`:759`). `ExactnessClass::{Exact,Snappable,OffLattice}` (`:71`); `Residuals{merge_max,vertex_max,angle_max,offset_max,outline}` (`:79`). Exact means every residual `< TOL`; snappable means a sparse lattice family (k·pi/8, k·pi/12, rational slopes, rings Z[sqrt2], Z[sqrt3]) moves every endpoint less than `SNAP_RADIUS` (`:1-50`). Works on a `Component` (CP segments), so it needs route (a), not bare lines.

## 10. Fixtures with forward sequences

| Fixture | Format | Rust that reads it |
| --- | --- | --- |
| `crates/oristudio-fold/tests/fixtures/classics/*.json` (4 files) | `{name, sheet:SheetShape, start, steps:[[{op:"fold"|"precrease"|"turn_over", fold:PlainFold}, expected]]}` | `tests/paths/mod.rs:55 classics()` replays through `State::fold/precrease/turn_over`; `tests/classics.rs:343` checks goldens; `examples/sequences.rs` times them |
| `tests/fixtures/fold-crane/crane-on-bird-base.json` | `{import:{fixture:"beloch/bird-base-petal.fold",orders,choice}, steps:[{name,op:{kind:valley|mountain|inside-reverse|outside-reverse,line:{via:"model",line:{n,d}},side,seed},choices,faces}]}` | `tests/crane.rs:129-232` **regenerates** it and fails if stale; no Rust replays it from the file (the TS wasm test does, `crane.rs:12-15`) |
| `tests/fixtures/fold-examples/*.osf` (22) | Ori Studio project JSON; sequence at `workspace.foldSequences[0]`: `{paper, steps:[{id,parent,op:{kind,..},choices,note,expect:"fs1:.."}]}` (branches by `parent`) | `WASM/tests/techniques.rs:7-70` (`apply` via `Bridge`), `WASM/tests/vertex.rs:1612-1680`, TS `foldExamples.wasm.test.ts` |
| `tests/fixtures/fold-regressions/*.osf` (15) | same | `WASM/tests/reversal.rs:54`; TS tests |
| `tests/fixtures/fold-samples/*.fold` (3) | FOLD CP with M/V/B, `U` + `oristudio:edges_fold_direction_hint` for precreases. Not sequences | `FOLD/tests/sinks/mod.rs:58`, `WASM/tests/io_node.rs:18` |
| `tests/fixtures/folding-sequence/fold/*.fold` (6) | FOLD CP, flat-foldable controls (not sequences despite the name; README says they are targets) | `treemaker-flatfold/tests/completion.rs:15-19`, `oracle-tests/tests/flat_folder_controls.rs` |
| `tests/fixtures/flat-folder/{kabuto,bad_twist,r069-s07,r271-s03}.fold` + `crane.svg` | FOLD CP, M/V/B only (kabuto: 19 vertices, 36 edges, 16 B, 11 M, 9 V) | kabuto: `FOLD/tests/steer_*.rs`, `WASM/tests/layer_session.rs`, `import_layer_order.rs:72`; others: `treemaker-flatfold/tests/completion.rs`, `oristudio-cp/tests/folding_seeded.rs:155` |
| `tests/fixtures/beloch/*.fold` | FOLD with `file_frames` (Beloch's committed sequence frames) | `FOLD/tests/beloch/mod.rs`, `tests/crane.rs`, `tests/beloch_replay.rs`. `beloch::matches(&State,&Frame)` (`mod.rs:412`) is a numbering-free equality check against a frame |

Replaying a stored `.osf` step through the engine is done through the bridge, not `State` directly: `Bridge::new()`, `bridge.sheet(&Paper)`, `bridge.apply(parent_handle:u32, &Op, &Choices) -> Result<Outcome<Landed>,..>` (`WASM/src/bridge.rs:139,144,413`; `WASM/tests/techniques.rs:23-37`). Wire `Op` is a kebab-case enum: `valley, mountain, precrease, unfold, refold, turn, rotate, rotate-3d, cp-jump, adjust-order, collapse, inside-reverse, outside-reverse, crimp, tuck, squash, petal, rabbit-ear, swivel, open-sink, closed-sink, unsink` (`WASM/src/wire.rs:94-142`). Ops name lines by anchors (`via: axiom|crease|free|model`).

Direct engine replay with no bridge (the best template): `FOLD/tests/paths/mod.rs:60-82` (loop over steps calling `state.fold(fold)`), or `FOLD/tests/support/mod.rs` helpers `imported`, `fold`, `refused`, `assert_valid` (`:19,121,133,183`), `mirrored(a,b)` (`:199`).

## 11. The removed sequencer (only what spec section 5 omits)

`git show 9505e1600^:crates/treemaker-sequence/src/lib.rs` (2892 lines; deleted in `9505e1600`, 31 Aug 2026, with its wasm exports and panel).

- It worked on `treemaker_fold::FoldDocument` plus `treemaker_flatfold::solve_flat_fold`, **never on `oristudio-fold`** (lib.rs:1-15 of that file). The engine now existing is the largest change.
- Search was a **depth-first stack** (`frontier.pop()`), `SequencePlanOptions{max_steps:64, max_states:1024}` (`:249-330`, `:845-857`). Best node = lexicographic min of `(active creases, unresolved regions, reverse steps)` (`:541-547`). Spec 6.2's "fewer folded creases first" matches. Visited key = sorted active crease indexes plus assignments (`:549-567`), not geometry.
- Reverse transitions were one of: `detect_simple_fold` (a vertex rule), `recognize_complex_moves` classified purely by crease count at an inside vertex (3 reverse, 4 rabbit ear, 5-6 molecule, more: simultaneous if valleys outnumber mountains else squash; `:1767-1785`), undone by `document_with_creases_reset` (`:1818`). Spec R1/R2 already cover that.
- Result `PlanStatus::{Complete,Partial,Unsupported,InvalidInput}`; `PlanScore{unresolved_creases, unresolved_regions, unsupported_steps, total_steps, layer_order_ambiguity, simultaneous_candidates}` is derived-orderable (`:780-830`, `:860`). Steps include `ManualChoice` for layer ambiguity and `UnsupportedRegion`, `ManualCollapse`, `SimultaneousCollapse` (`:1116-1127`). Useful vocabulary; spec 6.7 already differs on purpose.
- It had a separate `plan_reference_precreases` (`:715`) and an ML-readiness trace (`:729-775`). Neither is needed.
- Its `TargetState::from_fold` picked `selected_solution_index: 0` silently and only warned on ambiguity (`:73-140`), the origin of R3.

## 12. Tolerances

| Constant | Value | Where | Meaning |
| --- | --- | --- | --- |
| `TOL` | 1e-6 | `GEO/src/tol.rs:19` (re-export `FOLD/src/numerics.rs:13`) | positions, and radians for directions. Derived from Oriedita's `Epsilon::POINT` (2.5e-4 over 400) |
| `SNAP_RADIUS` | 2e-3 | `GEO/src/tol.rs:28` | exactness probe: how far a line may move onto its lattice |
| `MIN_FEATURE` | 1e-4 | `FOLD/src/numerics.rs:26` | near-miss band `TOL < d < MIN_FEATURE` is refused; new creases shorter, pieces thinner than half of it, are refused |
| `EXACT` | 1e-8 | `numerics.rs:41` | a vertex image this close to a snapped line is on it |
| `ANGLE_TOL` | 1e-6 | `collapse.rs:1555` | collapse angles |
| landmark `PROBE` | `MIN_FEATURE/10` | `landmarks.rs:86` | visibility probe depth |
| `PINCH_FRACTION` | 1/16 | `crease_marks.rs:45` | default pinch length |
| `AREA_TOLERANCE`, `POINT_TOLERANCE` | 1e-6 | `steer/restore.rs:74,78` | layer-order dialog restore |
| `MIN_EDGE` | `TOL*1e-2` | `GEO/src/convex.rs:29` | |
| canonical quantum | 1e-9 | `canonical.rs:226` | key rounding (finer than `TOL`) |

Band rule: `|d| <= TOL` on the line (snapped), `TOL < |d| < MIN_FEATURE` near miss, refused; `>= MIN_FEATURE` a side (`numerics.rs:1-10`, `Band::of` `:62`). Spec section 12 says "use the engine's existing values": use `TOL` for line identity, `MIN_FEATURE` for "thin", `EXACT` for point-on-line.

## Surprises: where spec section 6 and the code part

1. **`collapse` does not carry layers.** It is Import CP after the parent (`collapse.rs:42-49`): the order is re-completed as an import's n of m, face ids renumbered, and the free `collapse()` only replays a stored order. Spec 6.2 steps 2-3 ("re-folds a state from named crease changes", "carry layers") need the sequencer to do the carry: take the child's `WitnessOrder::of_state` (`witness.rs:163`), `resolve` it onto the derived pattern's faces (`:207`, same face set because Collapse keeps flat creases as face boundaries), drop pairs that no longer overlap, pass the rest as `FixedPair{kind:Seed}` to `ImportedPattern::complete_with` (`import/mod.rs:1263`). `FixedNotOverlapping` and `FixedContradictory` (`complete.rs:160-162`) are the refusals to expect. Unconfirmed: whether `resolve` accepts a partial pair list in this case; I read the code, not run it.
2. **A Collapse parent keeps the opened creases as flat creases.** "Open" leaves `Flat(letter)` creases in the pattern (`collapse.rs:CollapseTo::Open`), so the derived parent has precreases the real parent did not. The spec already says to ignore unfolded creases in search equality; the forward move then lands as a *refold* or fold along an existing crease. Unconfirmed how `fold` treats a line that already carries a flat crease on every layer (golden test suggests it refolds, `tests/golden.rs:195-212`).
3. **`canonical_keys` is not a pure "ignore unfolded creases" function.** It includes flat creases (`Fm`/`Fv`), marks, the view, and quantises at 1e-9 (finer than `TOL = 1e-6`), so two routes to one state can straddle a rounding boundary. It also compares creases edge by edge: a crease split into two edges in one state and whole in the other gives different keys; I found no merge of collinear same-kind pieces. Unconfirmed whether forward-folded and imported states always split at the same vertices.
4. **A `.fold` file cannot go to a state inside `oristudio-fold`.** FOLD parsing lives in `oristudio-cp`, and the map to `CreasePatternInput` is in the wasm crate (`WASM/src/io/kernel.rs:78`) or in a test helper (`tests/beloch/mod.rs:216`). Their mappings of `F` differ (cyan mark versus precrease hint). The committed kabuto has only B/M/V; the rest of Flat-Folder's corpus is unconfirmed.
5. **Every compound move returns an outcome enum.** `ChooseOrder`, `ChooseOpening`, `ChoosePocket` mean "ambiguous, pick one", not failure. Proving "result equals child" must enumerate `completions().picks(n)` and compare each (`choice_of` exists for matching a known order). Spec 6.2 step 4 does not mention this branch.
6. **The References planner has no finished native driver.** `plan_without_reference_finder` is documented as *not* how Ori Studio plans: the shipping driver is the browser's loop, which asks ReferenceFinder when the search fails, so any native result "is a ceiling on defects" (`planner.rs:1028-1042`). Bare-line input is `Planner::from_lines` (`:706`) and uses GEO's `Sheet{width,height}`, a different type from FOLD's `Sheet`.
7. **Layer order enumeration is per component with a cap of 1000 per component**, not a global list (`complete.rs:118`, `:217`). The "up to 16 orders" harness rule is `picks(16)`, but enumeration stability across runs is unconfirmed, and a truncated component means "at least n".
8. **No Rust painter exists for folded states**; `State::scene()` gives everything but the SVG writer is TypeScript (`paperSvg.ts:133`). A Rust SVG painter is new code, small.
9. **Unfold is not a function.** It is a plain fold along `crease_line` with `Seed::Flaps`. Undoing a move by "unfold" in the sequencer therefore means choosing the flap point and side, and the report lists it in `unfolded`.
10. **Fixtures do not include a replayable forward Rust sequence file except `classics/*.json`** (plain fold and precrease only). The compound-move sequences (`fold-examples/*.osf`) replay only through `oristudio-fold-wasm`'s `Bridge` or TypeScript (`crane-on-bird-base.json` is regenerated, not replayed, in Rust).
11. **Moves take lines in the parent's model frame**, which changes when the root changes between a derived parent and the real parent. A line stored from one state is not valid in another unless mapped through sheet points (`isometry(face)`); spec 6.2 step 4 needs that conversion.

## Questions not answered

- Whether `WitnessOrder::resolve` plus `complete_with` accepts a child order whose pairs partly no longer overlap (surprise 1).
- Whether the completion's enumeration order is deterministic across native and wasm.
- Whether the 748 Flat-Folder example files use assignments beyond B/M/V (only the committed kabuto was read).
- Per-family `CreaseDiff` shapes (squash, petal, and so on): not read, because that needs running the engine, which the task ruled out. `CompoundReport.{created,unfolded,refolded,reversed}` and `random::{reverse_fold,crimp_fold,tuck_fold,squash}` are the tools for it.
