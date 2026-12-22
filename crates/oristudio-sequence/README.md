# oristudio-sequence

Crease pattern to folding instructions. This crate holds the plan format, the
FOLD reader, the corpus loader, the finished-form enumeration, a small SVG
painter for folded states, the harness report and the sequencer's entry point.

The sequencer has no search yet: `sequencer::plan` returns a `failed` plan with
the stop reason `not_implemented`. The folds themselves are `oristudio-fold`'s.

```sh
CP_INSTRUCTIONS_CORPUS=/path/to/flat-folder/examples \
  cargo run -p oristudio-sequence --bin cp-instructions-report -- --set benchmarks
```

The report writes to `artifacts/cp-instructions/runs/`, which Git ignores. The
corpus designs belong to their authors and are never committed.

Licensed under either of MIT or Apache-2.0, at your option.
