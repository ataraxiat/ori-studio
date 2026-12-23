# DiagramExportModal tests fail at random on main

## Summary

`apps/web/src/components/diagram/DiagramExportModal.test.tsx` fails on most runs, on `main` and on `cp-instructions` alike, and a different set of its 17 tests fails each time. The failing assertions read a mock (`saveTextFile`, `writePdf` or `track`) right after `click(exportButton())`, before the export has called it. This branch does not change `apps/web/src/components/diagram/`.

## Evidence

Run on this machine on 2026-12-23, with no other heavy process running, Node v26.13.0 and `NODE_OPTIONS=--no-experimental-webstorage`:

```sh
npm --workspace @treemaker/web run test --ignore-scripts -- src/components/diagram/DiagramExportModal.test.tsx
```

| Checkout | Runs | Runs with a failure | Failures |
| --- | --- | --- | --- |
| `main` at `83c3cffc7` (a temporary worktree) | 5 | 4 | 8 |
| `cp-instructions` at `7a58e070f` | 5 | 5 | 8 |

The tests that failed on `main`:

- lays the pages out as spreads on one SVG: a spread in the preview, the sheet in the caption (3 runs)
- stops a PDF being written when the dialog closes, and saves nothing (2)
- says nothing of an enlarged step printed on the page after its area, and that step files leave its arrow out (Revision 2) (1)
- says the pages it writes carry the title block, where the first page has one (1)
- sends a print shop its bleed (1)

A typical failure:

```text
TypeError: Cannot read properties of undefined (reading '0')
 ❯ src/components/diagram/DiagramExportModal.test.tsx:308:44
    306|     await click(exportButton());
    307|     expect(writePdf).not.toHaveBeenCalled();
    308|     const saved = saveTextFile.mock.calls[0]![0] as {
```

The whole web suite failed only this file in the final validation of `cp-instructions` (1 failed, 23,278 passed).

## Likely cause

A guess, not checked: `click` waits a fixed number of microtasks or one act flush, and the export awaits more than that before it saves. Each test can wait for the mock to be called instead (`await vi.waitFor(() => expect(saveTextFile).toHaveBeenCalled())`).

## Not done

Phase 0 of `cp-instructions` recorded this file as passing. Whether it began to fail with Node 26, with machine load, or with a later commit on `main` is not known.
