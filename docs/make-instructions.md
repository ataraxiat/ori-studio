# Make folding instructions from a crease pattern

This guide tells you how to turn a crease pattern into a PDF of numbered folding diagrams with **Make Instructions**. It then lists the checks that only you can make. The feature is on the local branch `cp-instructions`, in the worktree `.claude/worktrees/cp-instructions`. The `main` branch does not have it.

## The pictures are in the Diagram workspace, not in the dialog

The **Make instructions** dialog shows the plan as numbered sentences. It has no pictures and no export. When you press **Diagram** at the bottom of the dialog, the app draws one picture for each step and puts the pictures in the Diagram workspace. You export the PDF from the Diagram workspace.

## Start the app from the branch

1. Go to the worktree:

	```bash
	cd ~/Projects/github/ori-studio/.claude/worktrees/cp-instructions
	```

2. Start the dev server on its own port:

	```bash
	DEV_SERVER_PORT=5230 scripts/dev-server.sh start
	```

3. Open `http://localhost:5230/` in your browser.
4. Click **Create a CP**.
5. Open the **Crease Pattern** menu and look for **Make Instructions…**.

If **Make Instructions…** is not in the menu, the server is not the branch's server. Stop it and start again from the worktree.

Use port 5230, not the default 5224. If a server from `main` already runs on 5224, the script reuses that server, and you get an app without the feature.

The script starts the server without a rebuild of the WebAssembly modules. The modules in the worktree match the branch. If you change Rust code under `crates/`, run this command before you start the server:

```bash
npm --workspace @treemaker/web run build:oristudio-fold-wasm
```

## Open a crease pattern

Every crease needs a mountain or valley letter. The planner refuses a pattern with unassigned creases.

### From a FOLD, CP, ORI, or ORH file

1. Choose **File > Open...**.
2. Choose the file.

**File > Import crease pattern…** does not take these files.

### From a PDF, SVG, or image

1. Choose **File > Import crease pattern…**.
2. Click **Choose file…** and choose the file.
3. Wait for the **Line groups** list.
4. Read the meaning that the app suggests for each group of lines. Change a meaning if it is wrong.
5. Select **I have checked what each group of lines means**.
6. If the dialog says "Snapping would move points", choose **Keep as drawn** or **Snap points**.
7. Click **Import**.
8. Fix the pattern in Edit if the review bar reports a problem.
9. Click **Continue** in the review bar. The **Make instructions** dialog opens.

The raster route for scanned pages and photographs needs the detector model. The model is not in the repository. See [the raster test](#raster-import) to set it up.

## Make the plan

1. Choose **Crease Pattern > Make Instructions…**.
2. Click **Make instructions**.
3. If the **Layer order** dialog opens, choose the finished form:
	1. Look at the **Folded** view.
	2. Use **Previous solution** and **Next solution** until the folded view shows the model that you want.
	3. Click **Apply**.
4. Wait for the plan. The dialog shows "Searching for moves", and then "Locating creases and replaying the sequence".

A plan takes about 10 seconds for the kabuto and about 3 minutes for `232_luibobby_MLG_Glasses.fold`. **Stop** ends the search and builds a plan from what the search found. **Cancel** ends the run and keeps the previous plan.

The finished dialog shows these items, in this order:

- The status: **Move by move**, **Collapse, then moves**, **Collapse only**, or **Failed**.
- A summary: how many creases named moves, known bases, and a guided collapse explain, and whether the replay from a blank sheet reached the finished form.
- The steps as sentences. Each step has one of these labels:
	- **Proved by replay**. The engine made the fold and reached the expected state.
	- **Guidance: only the start and end are proved**. This label is on a guided collapse.
	- **Judged by eye, not proved**. No folding construction was found for this crease.
- Three buttons under **Use this plan**.

## Build the diagram

1. Scroll to the bottom of the **Make instructions** dialog.
2. Under **Use this plan**, click **Diagram**.
3. Wait for "Diagram added" beside the button.
4. Close the dialog.
5. Click **Diagram workspace** in the left rail.

The **Diagram** button also adds the Fold sequence, so you do not need the other two buttons. **Fold sequence** adds the moves to the Fold workspace only. **Precrease cards in the Diagram** adds only the creasing steps.

Click **Diagram** one time for each plan. The new steps go after the steps that the Diagram workspace already holds. A second click adds a second copy.

## Export the PDF

1. In the **Page setup** pane of the Diagram workspace, open the **Diagram** section.
2. Type the model's name in the **Title** field.
3. Optional: in the **Layout** section, choose **Grid**. In a grid, every row reads from left to right.
4. Click **Export…** in the workspace header.
5. In the **Export diagram** dialog, click **Export PDF**.
6. Save the file.

Without steps 1 and 2, the PDF says "Add a title". The author line says "Your name here" until you change it in the title block.

## What the PDF holds now

The PDF has these parts:

- A title block with a picture of the crease pattern and the folded model.
- The creasing steps, one picture each. A picture shows the crease to make as a dashed line, earlier creases as thin lines, and the reference points as circles with letters.
- The moves, one picture each. A picture shows the paper before the move, with valley lines, mountain lines, and a fold arrow. A turn-over symbol stands between steps where the paper turns over.
- The finished model from the front and from the back.

You will see these gaps. They are known, and they are not fixed:

- The creasing steps have no fold arrow. A diagram drawn by hand shows the corner or edge that moves and where it lands.
- A move's caption names only the type of fold, for example "Mountain fold."
- The default layout, **Flow**, puts the steps along a curved gray band. Every second row runs from right to left. Choose **Grid** to avoid this.

## What you need to test

None of these checks has passed yet. For each check, write down the pattern, the solution you chose, the step number where a problem starts, and what you saw.

### Fold the kabuto

1. Open `tests/fixtures/flat-folder/kabuto.fold`.
2. Make the plan with the first solution, build the diagram, and export the PDF.
3. Fold the kabuto from the PDF with plain paper. Use no ruler and no printed crease pattern.

Pass: you reach the kabuto, and every step tells you where the fold goes.

### Fold the crane

1. Open `~/Projects/github/flat-folder/examples/instagram/004_traditional_Crane.fold`.
2. In the **Layer order** dialog, find the solution that matches `artifacts/cp-instructions/decision-final-moves-2/benchmarks/orders/crane/order-04.front.svg`. The harness made its best crane plan, a bird base and 9 moves, from that solution. Nobody checked that the dialog numbers its solutions in the harness's order, so match the solution by its picture.
3. Make the plan, build the diagram, and export the PDF.
4. Fold the crane from the PDF with plain paper.

Pass: you reach the crane. The creasing steps tell you how to find each crease by folding.

A test run on 29 December used the dialog's first solution. Its first six creasing steps said "Fold by eye along the line the picture shows." If you see that, you are on a different solution from the harness's best one.

### Fold frog-lily from its authored sequence

1. Open `tests/fixtures/cp-instructions/frog-lily.osf` with **File > Open...**.
2. Click **Fold workspace** in the left rail.
3. Fold paper along the 54 steps of the sequence.

Pass: the paper reaches the flat lily. The app authored this crease pattern, so this check confirms that the pattern folds on paper.

### Check the finished form of each benchmark

1. Open the folder `artifacts/cp-instructions/decision-final-moves-2/benchmarks/orders/`.
2. For each of `kabuto`, `crane`, `frog-lily`, and `modern`, open the `order-NN.front.svg` and `order-NN.back.svg` files of the best order. The best orders are kabuto 06, crane 04, frog-lily 01, and modern 00.

Pass: each picture shows the model that the designer intended.

### Read the plan for modern

1. Open `~/Projects/github/flat-folder/examples/instagram/232_luibobby_MLG_Glasses.fold`.
2. Make the plan with the first solution. The plan takes about 3 minutes.
3. Build the diagram and export the PDF.
4. Read the guided collapse step and the two moves after it.

Pass: you can follow the collapse from its pictures, and the two moves are reasonable to fold.

### Import a PDF

1. Import `apps/web/src/cp-workspace/vector-import/__fixtures__/kabuto-rgb.pdf` with **File > Import crease pattern…**.
2. Make the plan, build the diagram, and export the PDF.

Pass: the status is **Move by move**, and the PDF has a picture for every step.

### Raster import

1. Copy the detector model into the worktree as `AGENTS.md` describes under "CP detector eval work".
2. Run this command from the worktree:

	```bash
	node scripts/cp-detect/check-local-model-assets.mjs
	```

3. Import `apps/web/src/cp-workspace/vector-import/__fixtures__/scan.pdf`.

Pass: the review in Edit shows the detected crease pattern over the scanned page.

## Stop the app

```bash
DEV_SERVER_PORT=5230 scripts/dev-server.sh stop
```

## Related documents

- The design: `docs/specs/2026-12-22-crease-pattern-instructions-design.md`.
- The final report and its results: `implementation-plans/crease-pattern-instructions-report.md`.
- The app design for **Make Instructions**: `implementation-plans/make-instructions.md`.
