# FOLD import of a pattern with zero height adds non-finite points

## Summary

`oristudio-cp` imports a FOLD file whose vertices all share one y coordinate without an error, and every line it adds has NaN or infinite coordinates. Import (add) then merges those lines into the open document. Nothing downstream rejects them.

## Repro

Load this FOLD text with the CP wasm (`load_fold`), or merge it with `import_add`:

```json
{"file_spec":1.1,"frame_classes":["creasePattern"],"vertices_coords":[[0,0.5],[1,0.5]],"edges_vertices":[[0,1]],"edges_assignment":["M"]}
```

Probe run against `apps/web/src/generated/oristudio-cp-wasm` (built from this branch, package version 0.14.0), reading the segments back with `document_snapshot`:

| Input | `load_fold` | `import_add` into an empty document |
| --- | --- | --- |
| horizontal at y = 0.5, M | `(NaN, NaN) to (Infinity, Infinity)` | 1 segment, `(NaN, NaN) to (NaN, NaN)` |
| horizontal at y = 0.5, B | `(NaN, NaN) to (Infinity, Infinity)` | 1 segment, `(NaN, NaN) to (NaN, NaN)` |
| horizontal at y = 0, M | `(NaN, NaN) to (Infinity, Infinity)` | 1 segment, `(NaN, NaN) to (NaN, NaN)` |
| vertical at x = 0.5, M | `(-200, -200) to (-200, 200)` | 1 segment, `(100, -400) to (100, 0)` |

Zero height breaks it. Zero width does not, because the normalisation reads only the y extent.

## Code path

`crates/oristudio-cp/src/io/fold.rs`, `normalize_imported_fold_lines`: it maps `(min_x, min_y)` and `(min_x, max_y)` onto `(-200, -200)` and `(-200, 200)`. The scale is `target_a.distance(target_b) / source_a.distance(source_b)`, which is `400 / 0` when every vertex has the same y. When that y is 0 or below, `FoldImportBounds::default` seeds `max_y` with `f64::from_bits(1)` (Java's `Double.MIN_VALUE`), so the divisor is about 5e-324 and the scale is still infinite. The rotation from `angle` of a zero-length vector is NaN as well.

## Oriedita

Oriedita does the same. `third_party/oriedita/oriedita-data/src/main/java/oriedita/editor/export/FoldImporter.java` (`toSave`) calls `FoldLineSet.move(new Point(minX, minY), new Point(minX, maxY), new Point(-200, -200), new Point(-200, 200))`, and `FoldLineSet.move` (`origami/src/main/java/origami/crease_pattern/FoldLineSet.java`) divides `tc.distance(td) / ta.distance(tb)` with no guard. The kernel is faithful to upstream here. The Java behaviour is read from source, not run.

## What Ori Studio does today

The Import crease pattern dialog refuses chosen lines with zero width or zero height before they reach the kernel (`importBlock` returns `zero-extent`). Other FOLD routes (File > Import, Send to Edit from another workspace, opening a `.fold`) still reach the kernel unguarded.

## Options

- Refuse the import in the kernel with a typed error when the y extent is zero, as a documented departure from Oriedita.
- Keep the kernel bit-identical and refuse at the web boundary for every FOLD route (`importAddOristudioCpDocumentFromText` and the load paths), by checking the vertex extent before calling the wasm.
