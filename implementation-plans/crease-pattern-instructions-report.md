# Crease pattern to folding instructions: final report

This is the report that spec section 8.6 asks for at the end of Phase 6. The spec is `docs/specs/2026-12-22-crease-pattern-instructions-design.md`. The plan and its decision log are in `implementation-plans/crease-pattern-instructions.md`, and the app design is in `implementation-plans/make-instructions.md`. The work is on the local branch `cp-instructions`. Nothing was pushed.

## What you have now

You can open a crease pattern from a PDF page, an SVG, an image or a native file, review it over its source, and choose Crease Pattern > Make Instructions. The app chooses or asks for the finished form (the Layer order dialog opens when the pattern has more than one), plans the steps, and shows the plan with its status before its steps. One action then builds the precrease cards, a Fold sequence and a Diagram, which exports to PDF.

The build ships in move-by-move mode, by your decision (row 47). The sequencer searches backwards from the finished form for proven named moves of two families, plain folds and inside or outside reverse folds. The other families of spec 6.1, squash and petal among them, were not built (spec 8.2, Phase 2 of the plan). A petal fold reaches a plan only inside a known base's stored sequence, as in the bird base. A plan starts from the flat sheet, from a known base's stored sequence, or, when the search reaches neither, from one guided collapse of a creased sheet. Named moves then fold the rest, one numbered step each. Every plan is replayed from a blank sheet, and a plan whose replay does not reach the finished form is shown as `failed`. The search is on by default and in the fold wasm. CI also tests the build without it (`--no-default-features`), which is guided-collapse-only mode.

## The mode shipped and why

The Phase 3 decision (spec 8.3) ran three times, and then you chose the mode. The full rows are 36 to 50 of the decision log.

| Run | Commit | kabuto | crane | frog-lily | modern | Benchmark share | Held-out share |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0b (row 38) | `e5b4adb25` | pass, 1.000 | fail, 0.000 | fail, 0.333 | fail, 0.000 (227) | 0.333 | 0.110 |
| Round 1 (row 43) | `36c9ece13` | pass, 1.000 | pass, 0.607 | fail, 0.421 | pass, 0.035 (232) | 0.516 | 0.249 |
| Round 2 (row 44) | `ed89a678e` | pass, 1.000 | fail, no petal fold | pass, 0.456 | pass, 0.035 | 0.623 | 0.249 |
| Final (row 50) | `3edd315b9` | pass, 1.000 | pass, 0.607 | pass, 0.456 | pass, 0.035 | 0.524 | 0.249 |

"Share" is the mean share of folded creases that proven named moves explain. After round 2, the crane failed the move-by-move gate: its search explained all 89 creases with plain and reverse folds, but its best plan held no petal fold and no bird base, which the crane clause requires. The held-out share also stayed under half of the benchmark mean. Both allowed rounds were used, so rule 3 chose guided-collapse-only mode (row 44). That mode passed its own gate (spec 8.4) on every benchmark (row 45, `artifacts/cp-instructions/decision-final/`).

You then set rule 3 aside (row 47): "50 precreases and a single collapse step is antithetical to the original goal; step-by-step instructions are *the point*. If move-search could get that down to a bird base plus 9 moves, then that is the obvious direction to take." Two changes followed.

- Plans are ranked by the fewest folded creases left to a guided collapse, with creases that named moves and a known base's stored sequence explain counted alike, then by the fewest steps (row 48). Spec 6.2 counted named moves only. I had rejected this change in row 44, because it passes the gate by changing its measure. Your decision in row 47 is the reason it is in. With it, the crane's order 4 is the bird base and then 9 moves.
- The first final run failed `modern` on all 16 orders. Two defects caused it, and both are fixed (row 49). The guided collapse read its order at the centres of the creased sheet's faces, and a state reached by undoing moves can have a flat crease through such a centre. Also, when the best start did not assemble, the sequencer gave no plan, even when the finished form's own collapse would give one. A failed start now falls back to that collapse, which is the plan the build without the search makes.

`modern` was replaced once, as spec 8.3 allows (row 39). The original choice, 227 (Komatsu, Rabbit), had no proven named move from its finished state in any of its 16 orders in runs 0 and 0b (`collapse_only` on 16 of 16, share 0.000). Its replacement is 232 (Bobby Lui, MLG Glasses), the first pattern after 227 that met the conditions.

## Results in the shipped mode

The final run used commit `3edd315b9` with the move search on, the limits of spec 6.2 (20,000 states and 60 seconds of search per order) and up to 16 orders per pattern. The benchmarks and the held-out set ran one pattern at a time under a machine claim, so their times are comparable. The record is `artifacts/cp-instructions/decision-final-moves-2/decision.md`.

Every benchmark passes the move-by-move gate. Each best plan passes its final proof, and no move is left without a construction or a label.

| Benchmark | Best order | Status | Plan | Creases by moves, base, collapse | Slowest order |
| --- | --- | --- | --- | --- | --- |
| kabuto | 6 of 9 | `move_by_move` | 7 precreases, 8 moves, 1 repeat | 20, 0, 0 of 20 | 6.0 s |
| crane | 4 of 5 | `move_by_move` | 11 precreases, the bird base in 10 steps, 6 moves, 3 repeats | 54, 35, 0 of 89 | 3.0 s |
| frog-lily | 1 of 17 | `move_by_move` | the frog base in 29 steps, 10 moves, 5 repeats | 52, 62, 0 of 114 | 62.0 s |
| modern (232) | 0 of 16 | `collapse_then_moves` | 115 precreases, 1 guided collapse, 2 moves, 5 repeats | 21, 0, 583 of 604 | 176.8 s |

The crane's other four orders are `collapse_then_moves`: their searches do not reach the bird base. Every order of the other three benchmarks has the status of its best order. frog-lily's 17 orders are the first 16 and the order the engine produced while authoring it, as spec 6.1 asks. The slowest order, 176.8 seconds on modern, is within the gate's 5 minutes. Its search stops at the 60-second limit, and the rest is assembling the plan and proving it.

The held-out set, seen for the first time in run 0 and never tuned against:

| Pattern | Status | Named-move share | Slowest order |
| --- | --- | --- | --- |
| 001 Sailboat | `collapse_then_moves` | 0.286 | 0.5 s |
| 038 Yakko | `collapse_only` | 0.000 | 0.1 s |
| 045 Pig | `collapse_then_moves` | 0.656 | 19.8 s |
| 052 House | `collapse_then_moves` | 0.250 | 0.01 s |
| 073 Squirrel | `collapse_only` | 0.000 | 1.3 s |
| 113 Fox | `collapse_then_moves` | 0.302 | 4.1 s |

The held-out mean share is 0.249 and the benchmark mean is 0.524. Spec 8.3 asks for at least half, 0.262, and calls a lower share overfitting. This condition fails, as it did in rounds 1 and 2. Every held-out plan passes its final proof.

The baseline is the estimate in spec section 5: the removed sequencer's rules, applied to the 748 published patterns, could finish at most 5 patterns and could not take a first step on 510, including the crane. That is an estimate, made for the spec, not a measurement of the old code.

The broad run is partial. It tried one layer order per pattern, not 16, because planning got about 10 times slower after row 46, and ran 8 patterns side by side. I stopped it at 19:22 after 536 of the 755 files, to release the machine for the other session on this machine. The larger Instagram patterns took up to 10 minutes an order. The record is the per-pattern lines in `artifacts/cp-instructions/decision-final-moves-2/broad.log`. The run writes its full report only at the end, so the statuses of these plans were not recorded.

| Folder | Files | Reached | With a plan | No plan | Refused at import |
| --- | --- | --- | --- | --- | --- |
| `grids` | 375 | 375 | 375 | 0 | 0 |
| `instagram` | 366 | 161 | 90 | 55 | 16 |
| `original` | 2 | 0 | | | |
| `unsatisfiable` | 12 | 0 | | | |

"With a plan" means that the plan's replay from a blank sheet reaches the finished form. Against the baseline estimate of at most 5 finished patterns, 465 of the 536 files reached have such a plan. The baseline's other figure, no first step on 510 patterns, needs the plan statuses, which this partial run did not record.

The 16 refusals are patterns the importer does not take: unassigned creases (2), not flat-foldable (2), an unsupported sheet shape (6), layers stacked too deep (4) and too many faces (2).

The 55 Instagram patterns without a plan point to a regression from row 46. I reran 4 of them (010 Beaver, 020 Taiyaki Fish, 090 Man, 127 Unicorn): each fails with "a precrease does not land on the flat sheet", because the engine refuses to crease one of the plan's lines whole, from either side. 86 Instagram patterns were reached both here and in the guided broad run of row 45, which was before row 46. 18 of them had a plan for order 0 then and have none now, and 1 went the other way. That all 55 fail for this reason is an inference from the 4 reruns.

## What changed after the decision

The decision chose the mode. The work after it made the words of a plan true and followable.

- The FOLD export that Make instructions reads is in Edit's frame (y down), and the sequencer's reader assumed y up, so plans were mirror images of the pattern. The session now reads the export in Edit's frame. An asymmetric pattern proves it (commit `1f6bd1a60`).
- Every output names an earlier crease by the number that output gives the step that made it. Pinches say where they are made, mirror creases say where they run, and a By eye step points to its picture. A parity test holds the TypeScript wording to the crate's sentences (`f0a9c2c74`).
- The guided collapse step carries what spec 6.4 asks for: the creases to sharpen grouped by mountain and valley, a suggested working order as a numbered picture with mirror areas paired and the spec's sentence, and the finished model from the front and the back (`0c8d092b7`).
- Each precrease is replayed as much as its words say. Before this fix, the words said "make the whole crease" while the replay creased only the stretches the pattern needs, so later steps sighted points on paper that the replay never creased (row 46).
- The move search is on again, plans rank as row 48 says, and the two defects of row 49 are fixed (`1a7705082`, `b5a530858`, `3edd315b9`).

## Existing test failures from Phase 0

None. At the pinned commit, every existing test passed once two environment fixes were applied (rows 5, 6 and 9):

- The web tests run with `NODE_OPTIONS=--no-experimental-webstorage`, because this machine has Node 26 only and CI uses Node 22.
- The Rust tests leave out the Tauri desktop crate (`ori-studio`), because its build downloads ONNX Runtime and the download timed out.

## Final validation

The validation ran after the final run, at `3edd315b9`. Two gates failed there, and both were fixed in `7a58e070f`, which changes only a test and the formatting of a script. Those two gates passed when run again at `7a58e070f`.

| Gate | Command | Result |
| --- | --- | --- |
| Formatting | `npm run format:check` | Failed at `3edd315b9`: Prettier flagged `scripts/cp-instructions/kabuto-references-pdf.mjs`, a Phase 0 script. Passes at `7a58e070f`. |
| Clippy | `cargo clippy --workspace --exclude ori-studio --all-targets -- -D warnings` | Pass |
| Rust tests | `cargo test --workspace --exclude ori-studio` | Failed at `3edd315b9`: the stored step words test. `oristudio-bp` turns on serde_json's `preserve_order`, so a workspace build wrote each object's keys in another order. Passes at `7a58e070f`. |
| The build without the search | `cargo test -p oristudio-sequence -p oristudio-fold-wasm --all-targets --no-default-features` | Pass |
| Web lint | `npm run lint:web` | Pass |
| Translations | `npm --workspace @treemaker/web run i18n:check` | Pass |
| Web build | `npm run build:web`, which builds every wasm bridge first | Pass |
| Typecheck | `npm --workspace @treemaker/web run typecheck` | Pass |
| Web tests | `npm --workspace @treemaker/web run test` | 1 of 23,314 tests failed, in `DiagramExportModal.test.tsx`. That file fails at random on `main` too: 4 of 5 runs there and 5 of 5 here, on different tests each time. The issue draft is `implementation-plans/diagram-export-modal-flaky.issue.md`. |
| Script tests | `npm run test:scripts` | 184 pass, at `7a58e070f` |
| Browser legs | `scripts/cp-instructions/make-instructions-e2e.mjs`, five legs, headless, on the rebuilt wasm | All five pass |

The five browser legs drive the app the way a user does:

- `fold-kabuto`: a FOLD file to a PDF. The plan is `move_by_move` and took 9.5 seconds.
- `pdf-kabuto-rgb`: a PDF page, through vector import and review, to a PDF. The plan is `move_by_move` and took 4.0 seconds.
- `labelled-r069-s07`: a pattern with By eye steps. The plan and the PDF each carry the 5 labels.
- `cancel-modern`: Cancel ends the sequence worker, and the dialog keeps the earlier plan. That earlier plan is `collapse_then_moves` and took 194.5 seconds.
- `stop-frog-lily`: Stop ends the search and keeps what it found. The PDF carries the working order's sentence once and ends with the finished model from the back.

## Skipped checks

| Check | Why it was skipped |
| --- | --- |
| The Tauri desktop crate (`cargo test`, clippy and `npm run check:desktop`) | Its build downloads ONNX Runtime, which timed out here (row 6). This branch does not change `apps/tauri`. |
| C++ TreeMaker oracle parity | This branch does not change any `treemaker-*` crate or `tools/`. |
| `npm run diagram-corpus` | It needs Node 22, and this machine has Node 26 only. AGENTS.md asks for it when Diagram picture capture changes, and the Fold pull gained a back-side option (`foldPull.ts`). |
| Raster detection on PDF pages and images (Phase 6) | The detector model is not in the repository and could not be obtained here. The raster route reaches the detector with its page image, and the detection tests skip with a message (row 42). |
| The broad run at 16 orders per pattern | After row 46, planning is about 10 times slower. The final broad run tries one order per pattern and is labelled so. |
| The last 219 files of the broad run | I stopped it after 536 of 755 files at 19:22, so that the other session could have the machine. At the rate it had reached, the rest would have taken about 3 more hours. |
| Native-speaker review of the seven translations | No reviewer was available. The strings are machine-written. |

## Waiting on owner

These checks need your hands or eyes. None of them counts as passed.

1. Fold the kabuto from the output, with plain paper and no measuring. Action: open `tests/fixtures/flat-folder/kabuto.fold` with File > Open (File > Import crease pattern takes only PDFs, SVGs and images), choose Crease Pattern > Make Instructions, build the Diagram, export the PDF, and fold from it.
2. Fold the crane from the output in the same way. Action: open Flat-Folder's `examples/instagram/004_traditional_Crane.fold` with File > Open (the Phase 0 clone is at `/Users/griffin/Projects/github/flat-folder`), choose its fifth layer order in the Layer order dialog (order 4 in the harness, where its plan is the bird base and 9 moves), and repeat step 1.
3. Fold `frog-lily` once from its authored sequence, to confirm that the engine's crease pattern folds on paper. Action: open `tests/fixtures/cp-instructions/frog-lily.osf` in the Fold workspace and follow its 54 steps.
4. Look at the layer order that the harness used for each benchmark, and say whether it is the intended model. Action: open the pictures in `artifacts/cp-instructions/decision-final-moves-2/benchmarks/orders/` for kabuto, crane, frog-lily and modern, at the best order the report names.
5. Read the plan for `modern` and say whether its steps are reasonable to fold. Action: read the modern section of `artifacts/cp-instructions/decision-final-moves-2/benchmarks/report.md`.
6. Raster detection. Action: copy the detector model as `AGENTS.md` describes, run `node scripts/cp-detect/check-local-model-assets.mjs`, then import `apps/web/src/cp-workspace/vector-import/__fixtures__/scan.pdf`.

## Known limits

- The guided collapse, where a plan has one, is guidance: only its start and end states are proven (spec 6.4). The working order is a heuristic.
- The held-out share is under half of the benchmark mean, which spec 8.3 calls overfitting. The search explains benchmark creases better than it explains unseen patterns.
- Row 46 creases each precrease line whole, so that the words are true. That has two costs, and the next sequencer work is to word a line by its stretches where the whole line fails:
  - The engine can refuse to crease a line whole. The plan then fails, and the fallback to the finished form's collapse fails the same way. This is the likely cause of the 55 Instagram patterns without a plan in the partial broad run.
  - A whole line can split a face that a later move names, and the engine then refuses that move. The plan then falls back to the finished form's collapse, not to a start with fewer moves. In the partial broad log of the first final run this was 14 of 106 patterns (row 49).
- Planning time. In the browser, modern took 194.5 seconds for one order and the kabuto 9.5 seconds. Natively, modern's slowest order took 176.8 seconds. Stop and Cancel work while a plan is made.
- `frog-lily` was authored with the same engine that checks it, so it is weaker evidence than the other three benchmarks (spec 4).
- A guided collapse picture shows helper pinches, because Fold draws every flat crease on the paper at that moment. The kabuto's collapse in the build without the search shows one.
- A Fold draft that needs a tuck (`Placement::Over` or `Under`) is refused, because the sequence document cannot store the placement. The plan still shows, and only the Fold sequence is not made.
- The diagnostics readout in Edit can show an old foldability result just after an edit (row 42).
- The CP kernel turns a zero-height FOLD import into NaN points. The import dialog refuses such lines, but other FOLD routes reach the kernel unguarded. The issue draft is `implementation-plans/oristudio-cp-zero-extent-import.issue.md`.
- The plan fixtures for frog-lily and the move-search kabuto are older move-search plans. Their stored operations crease target lines in stretches, and the current code gives different plans for them. They test the reader and the words, not today's sequencer. The crane fixture (`crane-bird.plan.json`) is from the current ranking.
- The fold wasm grew from 6,313,479 bytes (2,441,484 gzip) before Phase 4 to 8,025,134 bytes (2,988,911 with `gzip -9`) with the move search, at commit `3edd315b9`.
- The labelled end-to-end check uses the repository fixture `r069-s07.fold`, because no corpus pattern with Approximate or By eye labels was found among about 40 tried.
