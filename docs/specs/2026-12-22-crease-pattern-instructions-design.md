# Crease pattern to folding instructions: design

**Status:** approved for autonomous execution
**Date:** 2026-12-22
**Base:** `zacharyfmarion/ori-studio` at commit `c68686225b3ca2dc951066887167938e5a1ffec1`

File paths below are relative to the repository root and were checked at that commit. The app itself was not built or run while writing this. Items marked **[my call]** were chosen by the author, not the owner, and can be changed.

**Autonomous execution.** The orchestrator is the agent that runs the build from Phase 0 to Phase 6. It makes every decision in this document without the owner, by the rules in section 8. Nothing in this document waits for the owner. Checks that only the owner can make, such as folding paper, are listed in section 8.6 and run after delivery. They do not block any phase.

In sections 6.1 and 7, "the owner" means the person who uses the finished app. Those sentences describe product behavior. The orchestrator builds and tests that behavior with scripted input.

## 1. Intent

Turn a crease pattern (CP), usually found as a PDF, image or SVG, into instructions a person can follow from a blank square.

- Creases are located by folding: edge to edge, point to point, through two marks. A printed CP, ruler, protractor or template is never needed.
- After creasing, instructions go move by move (reverse, squash, petal and so on) where that can be proven. Where it cannot, they fall back to a guided collapse.

The owner is a software developer building this for personal use.

### Success

1. The Phase 3 decision in section 8 reaches a recorded outcome, and the shipped mode passes its own gate: the move-by-move gate or the guided-collapse gate.
2. A PDF page, image or SVG goes from file to reviewed pattern to printed instructions inside one app.
3. No step claims something the engine has not verified, except steps visibly labelled as guidance or judgement.

### Non-goals

- Distribution, multi-user use, hosting, or upstreaming the work.
- 3D shaping, curved creases, wet folding, modular or multi-sheet models.
- Non-rectangular paper. The existing crease planner refuses it.
- Proving a sequence is the shortest or the designer's own.
- Machine-learned sequencing.

### Anti-goals

These would make the result a failure even if it runs.

- A plan reported as "complete" because the whole pattern was relabelled as one move.
- A "1/3 of the way along" instruction with no way to find that point by folding.
- An approximate crease presented as exact.
- Success only on patterns made to suit the code.

## 2. What exists and what is missing

| Stage | Already in Ori Studio | To build |
| --- | --- | --- |
| Open .cp, .fold, .ori, .orh | Yes | Nothing |
| Image to CP | Detect CP from Image (beta): `apps/web/src/components/CpDetectImportModal.tsx` | Nothing in the detector |
| SVG to CP | Loads as a picture only: `apps/web/src/lib/svgImage.ts` | Vector reader |
| PDF to CP | None found | Page picker, CP finder, vector reader, raster route |
| Review over source | Review & Fix: image underlay at half opacity, vertex move and pin | Reuse for vector imports |
| Locate creases by folding | References workspace; `crates/oristudio-precrease` | Restrict to the creases that need it |
| Perform a named move with real layers | `crates/oristudio-fold` | Nothing in the engine unless a gap is proven |
| Find the sequence of moves | Removed | **Sequencer** |
| Guided collapse | Fold workspace can hold a collapse step | Guidance content |
| Diagrams and PDF | Diagram workspace, with pulls from References and Fold | One action that assembles them |

## 3. Approaches

| Approach | Trade-off | Decision |
| --- | --- | --- |
| 1. Extend Ori Studio | Most stages exist. Large, fast-moving Rust and TypeScript codebase; GPL if distributed | **Picked by the owner.** No distribution is planned |
| 2. New app from its permissive crates | Full control, but review editor and diagrams must be rebuilt | Rejected |
| 3. Small tools around the app | Least code, but manual hand-offs and split instructions | Rejected |

## 4. Benchmarks

The owner chose the crane, the kabuto, a frog base model, and one moderately complex modern design.

| Id | Pattern | Source | Why |
| --- | --- | --- | --- |
| `kabuto` | Traditional kabuto, 20 folded creases | Flat-Folder `examples/instagram/002_traditional_Kabuto.fold` | Mostly simple folds; 9 valid layer orders |
| `crane` | Traditional crane, 99 folded creases | Flat-Folder `examples/instagram/004_traditional_Crane.fold` | Petal and reverse folds; 5 valid layer orders |
| `frog-lily` | Frog base continued to the flat stage of the traditional lily | Authored forwards in the Fold workspace (see below) | Repeated squash and petal folds with four-way symmetry |
| `modern` | Komatsu, Rabbit, 149 folded creases **[my call]** | Flat-Folder `examples/instagram/227_komatsu_Rabbit.fold` | A real 22.5° design; 64 valid layer orders |

Flat-Folder is `https://github.com/origamimagiro/flat-folder`. Crease and layer-order counts come from its files and `examples/instagram_data.csv`.

**`frog-lily`.** No ready-made CP was found. The orchestrator authors it with the Fold engine's own moves, follows the traditional lily sequence to its flat stage, and exports the CP. Commit the authoring sequence as a fixture so that the CP can be regenerated. Because the same engine creates and checks it, it is weaker evidence than the other three. Record that in the results. A paper fold by the owner is in section 8.6 and does not block.

**Held-out set [my call].** Do not tune against these or look at their results until the first decision run in 8.3: Sailboat (001), Yakko (038), Pig (045), House (052), Squirrel (073) and Fox (113), all from the same folder.

**Broad run.** All 748 readable `.fold` files in Flat-Folder's examples, for statistics only.

Designs belong to their authors. Keep the corpus outside Git and point to it with `CP_INSTRUCTIONS_CORPUS`. Tests that need it skip with a message when the variable is unset.

**Getting the corpus.** The vendored `third_party/flat-folder` has no examples. In Phase 0, the orchestrator clones Flat-Folder outside the repository, records the commit hash in the decision log, and sets `CP_INSTRUCTIONS_CORPUS` to its `examples` directory. `tests/fixtures/flat-folder/kabuto.fold` is a committed copy of the kabuto. If the corpus is absent, use that copy for the kabuto. If the clone fails and the crane, Rabbit or held-out files are unavailable, stop and report, because the Phase 3 decision cannot run without them.

## 5. Lessons from the removed sequencer

The crate `treemaker-sequence` was written on 22 May 2026 and removed in commit `9505e1600` on 31 August. The recorded reason is only that it "did not work out". The causes below are this author's reading of the code, available with `git show 9505e1600^:crates/treemaker-sequence/src/lib.rs`.

| Failure | Rule for this design |
| --- | --- |
| Named a move by counting creases at one vertex (3 = reverse fold, 4 = rabbit ear) | R1. Recognise moves from folded flaps, folded lines and layers |
| Undid a move by erasing that vertex's creases, which usually left a neighbour that could not fold flat | R2. An undo is a rewrite: open, reverse or restore creases across every affected vertex |
| Solved each state afresh and took the first layer order | R3. One layer order is chosen for the finished model and carried through every step |
| Checked that states fold flat, not that the move connects them | R4. Every move is replayed forwards through the Fold engine and must land on the expected state |
| Labelled a whole pattern as one "molecule collapse" and called it complete | R5. A collapse is never counted as a named move |
| Tested on six tiny patterns that suited its rules | R6. Real models are in the test suite before any search code |
| Built the UI and WASM bridge before the planner worked | R7. No UI before the Phase 3 decision in 8.3 |

An estimate made for this design re-created its eligibility rules. On the 748 published patterns, it could finish at most 5 and could not take a first step on 510, including the crane. Use this as the baseline in reports, labelled as an estimate.

Do not restore that crate. Its fixtures in `tests/fixtures/folding-sequence/` may be used as extra smoke tests only.

## 6. How it works

```text
PDF / image / SVG / .cp / .fold
   -> import and review          (exact CP in Edit)
   -> choose the finished form   (one layer order)
   -> sequencer, working backwards
   -> crease plan                (References planner, only for creases that need it)
   -> full replay from a blank sheet
   -> Diagram document -> PDF
```

### 6.1 Finished form

Import the CP through the Fold engine (`crates/oristudio-fold/src/import`). It completes layer orders and exposes the alternatives.

- One order: use it.
- Several: in the app, show the folded pictures through the existing Layer order dialog and let the owner choose. In the harness, for benchmarks, held-out and broad runs alike, try up to 16 orders **[my call]** in the engine's enumeration order. Report the result for each order, and report the best plan by the definition of "best" in 6.2. If any tried order passes, the pattern passes. For `frog-lily`, also report the order that the engine produced while authoring it.
- No valid order: stop with the engine's reason. Do not sequence it.

### 6.2 Sequencer

New crate: `crates/oristudio-sequence`, depending on `oristudio-fold` and `oristudio-geometry`. It has no browser or UI dependency. License it `MIT OR Apache-2.0`, matching its dependencies.

**Search direction.** Start at the finished state. Propose the last move, derive the state before it, prove it, and repeat.

For each candidate:

1. **Propose.** Find a flap or folded line whose arrangement matches a move family.
2. **Rewrite.** Derive the parent state by changing the letters of a specific set of creases: opened, reversed or restored. The `collapse` function in `crates/oristudio-fold/src/collapse.rs` already re-folds a state from named crease changes and is the first thing to try.
3. **Carry layers.** Pairs of layers the move does not touch must keep their order from the child state. Reject a parent that contradicts them.
4. **Prove.** Build the forward operation and apply it to the parent with the engine's real move (`State::fold`, `reverse_fold`, `squash`, `petal_fold` and so on). The result must equal the child.

**State equality.** Compare without face, edge or vertex numbers: sheet outline, folded creases with letters, and layer order. `crates/oristudio-fold-wasm/src/canonical.rs` has `canonical_keys`, which does this. Move the shared part to a place both crates can use rather than copying it. For search, ignore unfolded creases, view rotation and turn-over. For the final replay in 6.6, ignore only the view.

**Derive move signatures from examples.** Ori Studio's own research notes say some textbook crease changes, squash in particular, were unverified. For each family, perform the engine's forward move on several states and read `CreaseDiff` (`crates/oristudio-fold/src/summary.rs`). Build the undo rule from that evidence and keep the examples as tests.

**Move families, in build order.**

1. Valley and mountain folds through all or some layers
2. Inside and outside reverse folds
3. Petal fold
4. Squash fold
5. Rabbit ear and swivel
6. Crimp, tuck, and open and closed sinks

Start each family only when the previous one passes its tests. If no benchmark uses families 5 and 6, the move-by-move gate does not need them. Section 8.2 gives the budget for a family that does not pass.

**Symmetry.** When the same move applies to mirror-image or rotated flaps, treat it as one search step and one instruction with "repeat". Each copy is still proven separately.

**Search control [my call].**

- Best-first. Prefer states with fewer folded creases, then simpler families, then symmetric groups, then outer flaps.
- Remember visited states by their canonical keys.
- Default limits: 60 seconds and 20,000 states per layer order. Both are options.
- Deterministic: the same input and limits give the same plan. Use the state limit, not the clock, in tests.
- On hitting a limit, return the best proven result.

"Best" means the most creases explained by proven named moves, then the fewest steps.

### 6.3 Where the backwards search stops

| Remaining state | Result |
| --- | --- |
| Flat sheet | Complete |
| A known base | Use that base's stored sequence |
| Anything else | Guided collapse from the creased flat sheet to this state, followed by the proven moves |

**Known bases [my call].** Kite, blintz, preliminary, waterbomb, fish, bird and frog. Store each as a forward sequence replayed by the engine in tests. Match by geometry, allowing rotation, reflection, turn-over and swapping every mountain and valley. The single simultaneous collapse inside a preliminary or waterbomb base is accepted as a standard step and named as such.

### 6.4 Guided collapse

One numbered step containing:

- the flat sheet with every mountain and valley needed for this collapse, and no others
- the creases to sharpen first, grouped by mountain and valley
- a suggested working order for areas of the sheet, with mirror-image areas paired
- a picture of the resulting flat state, front and back

**Working order [my call].** Start at the interior vertex nearest the centre with the most folded creases, then work outwards along connected creases to the paper's edge. This is a heuristic. The step must say: "Suggested order. The areas fold together, so expect to move between them." Only the start and end states are proven.

### 6.5 Locating creases

Creases are not all made at the start. Each belongs to the first of these that applies:

1. **Made by a move on the folded model, with a clean reference.** Use the engine's landmarks and fold constructions (`landmarks.rs`, `axioms.rs`, `anchored.rs`). Example: "Fold the edge to the centre line."
2. **Precreased on the flat sheet, exactly.** Needed by a guided collapse, needed as an existing crease by a later move, or lacking a clean reference on the folded model. Use the References planner.
3. **Judgement fold.** No exact construction was found. Show the closest construction and its error as a percentage of the paper's side, or, for shaping such as a head angle, show the target picture. Label it "By eye" or "Approximate". The replay in 6.6 still uses the exact line from the CP, so it proves the design, not the accuracy of a fold made by eye.

Run `crates/oristudio-precrease` on group 2 only, not on the whole CP. Its helper creases and pinches stay in the instructions.

Moving a crease between groups can change the replay. Repeat until nothing moves, with a limit of 5 rounds, then report any crease still unresolved.

**Wording rules**

- Name edges, corners, existing creases, lettered points and visible flaps.
- A fraction may appear only as a description after the construction that finds it.
- Never use centimetres, degrees or coordinates in an instruction.

**Reference test.** On a unit square, the diagonal from (0, 0) to (1, 1) meets the line from (0, 1) to (1/2, 0) at (1/3, 1/3). Given a thirds grid, the plan must locate a third by folding. It may use this or another exact construction.

### 6.6 Final proof

Replay the whole result from a blank sheet: precreases, base or collapse, then every move. The final state must equal the chosen finished form. If it does not, the plan is invalid and is not shown as finished.

### 6.7 Plan output

A versioned JSON document from the crate, containing:

- input pattern hash, chosen layer order and tool version
- ordered steps: `precrease`, `base`, `guided_collapse`, `move`, `turn_over`, `repeat`
- for each step: engine operation, state before and after, creases affected, references used, and `proof`
- `proof` is one of `replayed`, `guidance` or `judgement`
- summary: folded creases explained by named moves, by bases and by collapse; time; states searched; stop reason

**Plan status**

- `move_by_move`: every fold is a proven named move or a known base
- `collapse_then_moves`: a guided collapse, then at least one proven move
- `collapse_only`: a guided collapse reaches the finished form
- `failed`: no valid finished form, or the final proof failed

## 7. Import and review

Built after the Phase 3 decision in section 8.3, in both modes.

### 7.1 Entry

One action, **Import crease pattern**, takes a PDF, SVG or image. PDF also needs a page number; show page thumbnails and default to page 1. Native files keep using File > Open.

| Source | Route |
| --- | --- |
| SVG with usable lines | Vector |
| PDF page with usable lines | Vector |
| PDF page that is a scan, or has too few lines | Render the page, then Detect CP from Image |
| SVG containing only an embedded image | Render, then Detect CP from Image |
| PNG, JPEG, WebP; clean, scanned or photographed | Detect CP from Image, unchanged |

The chosen route is shown and can be switched by the owner.

### 7.2 Vector reader

SVG and PDF readers produce the same thing: straight segments in page coordinates, each with stroke colour, width, dash pattern and source order, plus a page picture in the same coordinates.

**SVG.** Support `line`, `polyline`, `polygon`, `rect` and straight parts of `path`; nested transforms; `use`; `viewBox`; inline styles, attributes and `<style>` rules. Skip hidden elements. Never insert the SVG's markup into the app's page, run its scripts or fetch its links. Follow the safety approach in `svgImage.ts`.

**PDF.** Use `pdfjs-dist`, bundled locally with its worker. Read geometry through `page.getOperatorList()`. In current source, `OPS.constructPath` arguments are `[drawOp, [Float32Array | null], minMax | null]`. This is an internal format, so pin the exact version and isolate it in one adapter with fixture tests. Track transforms, save and restore, form objects, stroke colour, width and dash. Read filled thin rectangles as lines, because some drawing programs export strokes that way.

Report curves and ignore them. Handle encrypted or damaged files with a plain message.

### 7.3 Finding the CP on a page

- Look for square or rectangular outlines containing many connected segments, including rotated ones and outlines made of separate lines.
- Rank by the number of enclosed connected segments. Draw a box around the best match and offer the others.
- The owner can always drag the box. If nothing is found, start with the whole page.
- Drop text, page furniture and anything outside the box.
- One CP per import.

### 7.4 Line meaning

Group lines by colour, dash and width. Show each group highlighted on the page with a suggested meaning: mountain, valley, border, auxiliary or ignore.

- Suggest red as mountain and blue as valley, and dash-dot as mountain and dashed as valley.
- Always require confirmation. Conventions vary, and swapping every mountain and valley also folds flat, so checks cannot detect a full swap.
- If M/V cannot be distinguished, import as unassigned. The owner must assign creases before sequencing **[my call]**.

### 7.5 Clean-up

Merge duplicates and collinear pieces, split at crossings, join endpoints within tolerance, and scale the outline to the paper. Then use the existing exactness check (`crates/oristudio-precrease/src/exactness.rs`). If it proposes snapping, show the largest movement and ask first. Never move a point silently.

### 7.6 Review

Every route ends in the same review in Edit:

- the source picture under the CP, aligned, with an opacity control and a quick show/hide
- existing tools to add, delete, move, pin and reassign creases
- foldability problems marked on the pattern, with next and previous
- **Continue** is blocked while the pattern cannot fold flat, with the reason shown

Images reuse the current Review & Fix path. For vector imports, reuse its parts: `importAddOristudioCpText`, the image annotation and the underlay logic near `repairAnnotations` in `CpDetectImportModal.tsx`. Extract shared code rather than copying it. The solver region is only for detected images.

Detection quality is a known limit. In the project's September 2026 results, 19 of 61 curated images and 412 of 484 rendered ones were recovered with every vertex and edge correct. Keep the review easy; do not try to improve the detector here.

### 7.7 Instructions in the app

**Make instructions** runs the sequencer in a worker with progress and Stop, then shows the plan status before anything else. It builds:

- References cards for precreases
- a Fold sequence for the base or collapse and all moves
- a Diagram document using the existing pull code (`apps/web/src/diagram/references/referencesPulledSteps.ts`, `apps/web/src/diagram/fold/foldPull.ts`)

The owner can edit and export it as usual. Guidance, judgement and approximate steps keep their labels in the PDF. If the pattern changes, mark the plan out of date.

In guided-collapse-only mode (8.4), the Fold sequence holds only the base or the collapse. The plan view says that named moves are not available in this build.

## 8. Delivery order

### 8.1 Running rules

- Work on a local branch `cp-instructions` cut from the fork's `main`. Upstream code stays at the pinned commit until the work is delivered.
- Commit at the end of each phase and each decision round. Do not push. `AGENTS.md` forbids a push without an explicit request.
- Create `implementation-plans/crease-pattern-instructions.md` in the format that `AGENTS.md` gives. Keep its checklist current.
- Keep a decision log in that file, under `## Decisions`. Write one row for each decision: what was decided, the rule in this document that decided it, the evidence, and the result. The owner reads this log after delivery.
- Write full reports and state pictures to `artifacts/cp-instructions/`, which Git ignores. Corpus designs belong to their authors, so commit summary tables only, not pictures of corpus models.
- Run every decision from a clean build of a committed state, with the corpus unchanged. A pass that needs a hand edit to data does not count.
- If the code contradicts this document, follow the code. Change the design only as far as the contradiction needs, and record the change in the decision log.

Stop and report only in these cases. In every other case, continue.

- The pinned commit does not build, and a minimal toolchain fix does not make it build.
- The corpus cannot be obtained (section 4).
- An existing crate needs a change, and no minimal failing test can show the problem (section 10).

### 8.2 Phases 0 to 3

#### Phase 0: Baseline

Build the app and run its existing tests at the pinned commit. Record failures that already exist in the decision log. Do not fix them unless they block this work. Clone the corpus as section 4 describes.

Run the kabuto through References and export its diagram as a PDF. Drive the app with a headless Playwright script that follows the repository's browser rules. If the scripted route fails, run `oristudio-precrease` on `tests/fixtures/flat-folder/kabuto.fold` in a Rust test instead, and record why the app route failed.

#### Phase 1: Harness first

Create the crate, plan format, corpus loader and a command-line report. For each benchmark, enumerate up to 16 layer orders. Write front and back pictures of each order to `artifacts/cp-instructions/`, and store the list with each order's index. Add benchmark tests that fail because nothing is implemented. Report per pattern and per order: status, creases by category, steps, time, states and stop reason.

#### Phase 2: Undo and prove

Build families in the order in 6.2. For each, use two kinds of test:

- **Round trip.** Fold forwards with the engine, undo, and require the parent among the proven candidates. Use existing sequences in `tests/fixtures/` and the crate's seeded random sequences (`random-sequences` feature).
- **Rejection.** Near misses, blocked layers and altered letters must not be accepted.

**Budget [my call].** If its round trip and rejection tests pass, a family passes. Give each family 3 fix-and-rerun cycles after its first complete implementation. If it still does not pass, disable it behind a Cargo feature and record the failing tests in the decision log. Then continue to the next family. If family 1 or 2 fails its budget, skip the remaining families and go to Phase 3 with the families that pass.

#### Phase 3: Search, bases and creasing

Add search, known bases, guided collapse, crease locating and the final proof. Then make the decision in 8.3.

### 8.3 Phase 3 decision

The orchestrator makes this decision, records it and continues. No owner review takes place.

**Decision run.** Run the four benchmarks, the held-out set and the broad run with the limits in 6.2. The first decision run is the first time that the orchestrator looks at held-out results.

**Move-by-move gate.**

| Benchmark | Pass |
| --- | --- |
| `kabuto` | `move_by_move` |
| `crane` | `move_by_move`, with petal and reverse folds as named moves unless they are inside the matched bird base |
| `frog-lily` | `move_by_move` |
| `modern` | `move_by_move`, or `collapse_then_moves` with at least 2 proven named moves after the collapse |

Also required for a pass:

- Every plan passes the final proof in 6.6.
- Every precrease has a folding construction or an honest label.
- Each benchmark finishes within 5 minutes per layer order on the build machine **[my call]**.
- The held-out mean share of folded creases explained by proven named moves is at least half of the benchmark mean **[my call]**. A lower share is overfitting.

Fix a final-proof failure before you apply the rules. A failed proof is a defect in the code, not a missing feature, and its fix does not count as a round.

**Rules.** Apply these in order after every decision run.

1. If the move-by-move gate passes, choose move-by-move mode and go to Phase 4.
2. If all of these are true, choose another round of sequencer work:
   - Fewer than 2 rounds of sequencer work are used **[my call]**.
   - For each failing benchmark, the report names a family or rule and the state where it fails.
   - This is the first round, or the previous round explained more benchmark creases by proven named moves. That round also did not lower the held-out share.
3. Otherwise, choose guided-collapse-only mode (8.4) and go to Phase 4.

Thus, if more sequencer work fails, the result always falls back to guided collapse only.

**A round of sequencer work.** Work only on the failures that the report names. For each fix, add round trip and rejection tests first. Do not tune against held-out patterns. The round ends with a new decision run, and then the rules apply again.

**Replacing `modern`.** Replace `modern` once, but only if no proven named move applies to its finished state in any tried order and that is its only failure. Take the lowest-numbered file after 227 in Flat-Folder's `examples/instagram` that meets all of these conditions:

- It is not in the held-out set.
- It has at least 100 folded creases in `examples/instagram_data.csv`.
- At least one proven named move applies to its finished state.

Record the swap and its evidence in the decision log, and report the original `modern` result as well.

**Record.** For each decision, write these items in the decision log: the results table, the rule that applied, the mode or round chosen, and the commit that the run used. Write the state pictures for each failure to `artifacts/cp-instructions/`.

### 8.4 Guided-collapse-only mode

In this mode, the app ships without named-move search.

- Make instructions produces precreases and one guided collapse from the creased flat sheet to the finished form. If the finished form matches a known base (6.3), it uses that base's stored sequence instead.
- The plan status is `collapse_only`. If a known base matches, the status is `move_by_move`. The final proof in 6.6 still applies.
- The named-move search stays in `oristudio-sequence` behind the Cargo feature `move-search`. The feature is off by default and off in the WASM build. Its tests keep running with `cargo test -p oristudio-sequence --features move-search`.
- The plan view says that named moves are not available in this build.

**Guided-collapse gate.** Each of the four benchmarks must meet these conditions:

- The plan status is `collapse_only` or `move_by_move`.
- The final proof passes.
- Every precrease has a folding construction or an honest label.
- The run finishes within 5 minutes per layer order.

If a benchmark fails this gate, use at most 2 rounds to fix it **[my call]**. If it still fails, record it as `failed` with the reason and continue to Phase 4. The app shows `failed` for that pattern, as section 6.7 requires.

### 8.5 Phases 4 to 6

Both modes continue through these phases.

#### Phase 4: Make instructions

WASM bridge, worker, plan view and Diagram assembly.

#### Phase 5: SVG and vector PDF import

Shared vector model, readers, CP finder, line meaning and review.

#### Phase 6: Raster routes

Send PDF pages and image-only SVGs into the existing detector. Make sure that clean, scanned and photographed images still work.

The detector model is not tracked. Copy it as `AGENTS.md` describes, then run `node scripts/cp-detect/check-local-model-assets.mjs`. If the model cannot be obtained, the raster tests skip with a message. Record that in the final report. Vector import and native files must still work without the model (section 10).

### 8.6 Owner checks after delivery

These checks need the owner's hands or eyes. The final report lists each one as "waiting on owner", with the one action to take. They do not count as passed.

- Fold the kabuto and the crane from the output, with plain paper and no measuring.
- Fold `frog-lily` once from its authored sequence, to confirm that the engine's CP folds on paper.
- Look at the layer order that the harness used for each benchmark, and say whether it is the intended model.
- In move-by-move mode, read the plan for `modern` and say whether its steps are reasonable to fold.

**Final report.** At the end of Phase 6, write a report with these items:

- the mode shipped and the decisions that led to it
- benchmark, held-out and broad results, with the estimate in section 5 as the baseline
- existing test failures from Phase 0
- skipped checks, each with its reason
- the list in 8.6

## 9. Testing

- **Sequencer:** round trip, rejection, determinism, layer carrying, final proof, and benchmarks.
- **Never-lie tests:** a corrupted step must fail the proof; a collapse must never count as a named move; a judgement fold must keep its label through to the diagram.
- **Creasing:** the thirds test in 6.5; no measurement words in output; approximations are never used as references for later steps labelled exact.
- **Import fixtures:** the same known CP exported as SVG and PDF with different transforms, colours, dash styles, page positions and stroke-as-fill, compared with the original geometry. Add a multi-page PDF, a scanned page, a page with two CPs, and a PDF with no CP.
- **Review:** the overlay stays aligned after crop, rotation and scaling.
- **End to end:** one PDF page through to exported instructions.

Follow `AGENTS.md`. Relevant commands are `cargo test --workspace`, `npm run lint:web`, `npm run typecheck:web` and `npm run test:web`. Rebuild WASM after Rust changes; the repository warns that a stale build can pass checks silently.

## 10. Constraints

- Personal use only. The combined app is GPL-2.0-or-later. The detection model has no declared licence, so do not republish it.
- Files stay on the computer. No new analytics events and no uploads.
- Dev builds include detection. The model downloads from `oristudio.dev`; if unavailable, vector import and native files must still work.
- Stay on the pinned commit through Phase 6. After delivery, merge upstream only on purpose, and rerun the benchmarks.
- Keep changes to existing crates small. If the Fold engine refuses a legal move, add a minimal failing test before changing it.

## 11. Risks

| Risk | Response |
| --- | --- |
| Search grows too fast. ORIZU, a similar research system, is reported to have needed about 1,780 s and 22,665 states on one example | Limits, symmetry grouping, best-first order, collapse fallback |
| A flat start and end do not prove paper can physically move between them | Require the engine's named move. The owner folds the benchmarks after delivery (8.6) |
| A CP shows only the base, so there are no finishing moves to find | `collapse_only` is an honest result |
| The input's layer order differs from the designer's | The harness tries up to 16 orders. The owner picks the folded form in the app and reviews the harness's choice after delivery (8.6) |
| Some lines cannot be constructed exactly | Approximate label with error, or judgement fold |
| PDF internals change | Pinned version, one adapter |

## 12. Left to the builder

- Internal module layout and type names
- How undo candidates are indexed for speed
- Exact tolerances, using the engine's existing values where they exist
- Thresholds for "usable lines", tuned on fixtures
- Visual details, following the app's existing components
