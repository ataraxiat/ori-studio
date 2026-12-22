# Crease pattern to folding instructions

## Goal

Turn a crease pattern (from a PDF page, an image, an SVG or a native file) into instructions that a person can fold from a blank square. Creases are located by folding. After creasing, the steps are named moves that the Fold engine proves, where that is possible, and an honest guided collapse where it is not. The design is `docs/specs/2026-12-22-crease-pattern-instructions-design.md` (the spec). This plan tracks its delivery order (spec section 8) and holds the decision log that the spec requires.

## Approach

The work follows the spec's phases in order. Each phase ends in a commit on the local branch `cp-instructions`.

1. Phase 0 records the baseline: the build, the existing test results, the corpus and one References-to-PDF run.
2. Phases 1 to 3 build `crates/oristudio-sequence`, a Rust crate with no UI. It searches backwards from the finished model, proves every move by replaying the engine's real forward move, and stops at a flat sheet, a known base or a guided collapse.
3. The Phase 3 decision (spec 8.3) chooses move-by-move mode or guided-collapse-only mode from a recorded benchmark run.
4. Phases 4 to 6 add the app surface: Make instructions, SVG and vector PDF import, and the raster routes.

The orchestrating agent makes every decision without the owner. Each decision is a row in the log below.

## Affected Areas

- `crates/oristudio-sequence` (new)
- `crates/oristudio-fold`, `crates/oristudio-fold-wasm` (small changes only, each with a failing test first)
- `crates/oristudio-precrease` (called, not changed, unless a failing test shows a need)
- `apps/web` (Phases 4 to 6)
- `artifacts/cp-instructions/` (ignored by Git: reports and pictures)

## Checklist

- [x] Phase 0: baseline build and tests, corpus, kabuto through References to a diagram PDF
- [x] Phase 1: crate, plan format, corpus loader, command-line report, layer orders, failing benchmark tests
- [ ] Phase 2: move families with round-trip and rejection tests
- [ ] Phase 3: search, known bases, guided collapse, crease locating, final proof
- [ ] Phase 3 decision (spec 8.3)
- [ ] Phase 4: Make instructions (WASM bridge, worker, plan view, Diagram assembly)
- [ ] Phase 5: SVG and vector PDF import
- [ ] Phase 6: raster routes
- [ ] Final report (spec 8.6)

## Decisions

| # | Decision | Rule | Evidence | Result |
| --- | --- | --- | --- | --- |
| 1 | Work on branch `cp-instructions`, cut from `main` at `83c3cffc7` (the pinned `c68686225` plus two docs commits), in the worktree `.claude/worktrees/cp-instructions` so that the main checkout stays on `main` | 8.1 | `git log --oneline -3` | Branch created |
| 2 | Install the pinned Rust 1.96.1 with the `wasm32-unknown-unknown` target. Build `wasm-pack` 0.13.1 (the version in `scripts/wasm-pack.json`) from crates.io with `--locked`, because that release has no prebuilt binary for `aarch64-apple-darwin` | 8.1, minimal toolchain fix | `rustc 1.96.1`, `wasm-pack 0.13.1` | Toolchain ready |
| 3 | Clone Flat-Folder to `/Users/griffin/Projects/github/flat-folder` at `d50004815fb738d009e5b87b2307fbaefa717ef0`, and set `CP_INSTRUCTIONS_CORPUS=/Users/griffin/Projects/github/flat-folder/examples` | 4 | `git rev-parse HEAD` in the clone; 755 `.fold` files under `examples/` (the spec counts 748 readable ones; the broad run reports which files do not load) | Corpus available |
| 4 | Run builds, test runs and corpus runs only while this run holds the machine claim on the board of the session in `~/Projects/ledger-agent`, which benchmarks inference backends | Owner instruction for this run | Claim commit `62381d6` in that repository | In force |
| 5 | Run the web unit tests with `NODE_OPTIONS=--no-experimental-webstorage` | 8.1, minimal toolchain fix | The machine has Node 26 only; CI uses Node 22. Under Node 26, 1020 jsdom tests fail on `localStorage` being undefined (`artifacts/cp-instructions/phase0/test-web.log`). With the flag, a failing file passes 17 of 17 | Web baseline rerun with the flag |
| 6 | Run the Rust baseline as `cargo test --workspace --exclude ori-studio` (the Tauri desktop crate) | 8.1 | The first run stopped in `ort-sys`, which timed out downloading ONNX Runtime from `cdn.pyke.io`. The desktop crate is outside this work, and the download is large while the disk had 12 GB free | Rust baseline rerun without it |
| 7 | Build with a local, untracked `.cargo/config.toml` in the worktree: incremental compilation off, `line-tables-only` debug information, none for dependencies | Disk safety | The first baseline grew `target/` to 14 GB and the disk fell to 7 GB free (other sessions build on the same disk). After clearing this run's own `target/debug`, 25 GB were free | In force for every build in this run |
| 8 | The kabuto goes through References to a diagram PDF in the app, driven by `scripts/cp-instructions/kabuto-references-pdf.mjs` (headless Playwright). The Rust fallback was not needed | 8.2 Phase 0 | `artifacts/cp-instructions/phase0/kabuto-references.pdf` (2 pages, 32153 bytes): 12 References steps and 4 turn-overs. Playwright 1.60.0 wants headless shell 1223, which is not installed, so the script uses the newest cached shell (1246), still headless | Done |
| 9 | Record the baseline at the pinned state: no existing test fails once the two environment fixes above apply. Rust: 308 test binaries pass under `cargo test --workspace --exclude ori-studio --exclude oristudio-sequence`; the one failing target is this run's in-progress `cp_instructions_frog_lily`, not pinned code. Web: `build:web`, `typecheck:web` and `lint:web` pass; `test:web` passes 22778 tests (1 expected fail, 34 skipped) with the Node flag | 8.2 Phase 0 | `artifacts/cp-instructions/phase0/summary.txt`, `summary-rerun.txt` and their logs | No existing failures to carry |
| 10 | The FOLD reader maps `F`, `C` and `J` to auxiliary lines and refuses `U` | 6.1, 7.4 | A finished form folds only its M and V creases; spec 7.4 makes the owner assign letters before sequencing. The corpus holds 3813 `U` edges, so some broad-run files are refused with `fold_unassigned_crease` | In `crates/oristudio-sequence/src/fold_input.rs` |
| 11 | Count folded creases after engine import (collinear pieces merged), for every share in reports and the 8.3 rules | 8.3 | The crane file has 99 M and V edges (the spec's count); the imported state has 89 folded creases. One basis for benchmark and held-out alike | Report shows both |
| 12 | Benchmark gate tests are `#[ignore]`d and run with `--ignored` | 8.2 Phase 1 | Failing gates inside `cargo test --workspace` would hide every later regression | `crates/oristudio-sequence/tests/benchmarks.rs` |
| 13 | The committed kabuto fixture is the mirror image of the corpus file (M 11 and V 9 against M 9 and V 11); both give 9 orders and 20 folded creases. Benchmark runs use the corpus file; the fixture is only the fallback the spec names | 4 | Phase 1 report | Noted |
| 14 | Tighten the crane gate: petal folds may sit inside a matched bird base, but the reverse folds must be named moves | 8.3 | The harness first accepted a bird base with no reverse folds | `crates/oristudio-sequence/src/gate.rs` |
| 15 | The broad set leaves out the six held-out files unless the run is a decision run; the held-out set needs `--decision-run` | 4, 8.3 | A broad run would otherwise show held-out results early | Guard tested by running the real binary |
| 16 | Author `frog-lily` as a 54-step Fold sequence (`tests/fixtures/cp-instructions/frog-lily.osf`): preliminary base by diagonal folds and two squashes, four squashes, four petal folds (each after two edge-to-centre precreases), the lily's eight edge-to-centre narrowing folds, and four petals down. Its crease pattern (`frog-lily.fold`, M 46, V 86, F 36 edges) has 7056 valid layer orders on re-import; the authored order is index 5861. `crates/oristudio-fold-wasm/tests/cp_instructions_frog_lily.rs` replays the sequence, checks every step's fingerprint, and checks that the crease pattern folds back to the authored state | 4 | Test passes (2 of 2); a changed step makes it fail (checked by the delegate twice and restored) | Fixture committed. Weaker evidence, because the same engine authors and checks it |
| 17 | For `frog-lily`, the harness tries the first 16 orders and also the authored order, which it finds by comparing forms once Phase 2's equality exists | 6.1 ("also report the order that the engine produced while authoring it") | The authored order is index 5861 of 7056, far past the first 16 | To build in Phase 2 or 3, before the decision run |
| 18 | The finished form is the state its M and V creases fold to. `F` creases are not targets: the final proof compares folded creases, letters and layer order, and allows flat creases that the plan itself records (precreases, helper creases, pinches) | 6.6, 6.1 | `F` means flat in the finished model; the crane has 20 such edges, `frog-lily` 36 | Applies to every benchmark |
| 19 | Move `canonical_keys` (flat and spatial) into `oristudio-fold`; the bridge re-exports it | 6.2 ("move the shared part ... rather than copying it"), 10 | The fs1 digest over 11884 random flat states is `24541e52e2d9fa83` before and after; the bridge's `techniques`, `io`, `collapse`, `partial`, `reversal` and spatial tests are unchanged | Commit `5878ba8b9` |
| 20 | State equality compares merged folded crease runs with letters, and the layer order read at coinciding sheet points with FOLD's root-independent sign, in both directions. `Search` ignores flat creases and the view; `Replay` ignores only the view and allows listed extra flat creases | 6.2, 6.6, 18 | `tests/equality.rs`: each of 18 classic states matches exactly one order of its own re-import; kabuto's 9 orders are pairwise different; a changed letter, a swapped layer pair and a mirror image are detected | Commit `4f74ab3b6` |
| 21 | A rewrite carries a layer pair from the child only when the same motion takes both of its faces to the parent, instead of every overlapping pair | 6.2 step 3 ("pairs of layers the move does not touch"), code over brief | Carrying every pair refused 4 of 188 true parents (a mountain depth fold, a tuck, two random seeds); with this rule all 188 are found, 125 of them with a partial carried list | In `src/rewrite.rs` |
| 22 | Family 1 (valley and mountain folds through all or some layers) passes: round trip over 11 classic and 174 random folds with no miss; rejection of an altered letter, a blocked flap, near-miss lines and a corrupted fold | 8.2 budget | Cycle 1 of 3: one code fix (a tucked flap undone by a per-flap rewrite) and three test premises corrected. 3 random steps that only unfold leave no folded crease, so rule R1 cannot propose them; they are counted and skipped | Family 1 passes |
| 23 | Start the Phase 3 parts that do not depend on move families while families 2 to 6 run: the replayable plan operation, known bases, guided collapse and final proof on one branch, the crease-locating primitives on another. The search loop, its integration and the decision run still wait for Phase 2 | 8.2 (order of phases), R6, R7 | Families are built one after another and each takes about an hour; these parts use only the Phase 2 core (equality, rewrite, prove). No UI is built before the decision | Branches `cp-terminal` and `cp-creasing` |
| 24 | Crease locating (6.5) as primitives in `src/creasing/`: group 2 runs the precrease planner on the requested lines only; group 1 searches the folded model's landmarks and axioms for a clean reference, preferring O2, O3, O1 and visible landmarks; group 3 labels Approximate with the error as a percentage of the side (3% limit, a tunable) or By eye. The native planner has no ReferenceFinder, so the approximate search is this crate's own, and group 3 counts from it are a ceiling | 6.5, 12 | `tests/creasing.rs` 20 passed: the thirds grid plans exact in 7 steps and replays through the engine; kabuto's 13 lines plan 13 exact; an exact step citing an approximate one is refused at compile time and when read back from JSON; the wording checker refuses units, coordinates and decimals | Branch `cp-creasing` |
