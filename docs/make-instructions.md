# Make folding instructions from a crease pattern

**Make Instructions** turns a crease pattern into a PDF of numbered folding diagrams. Each step in the PDF is a picture of the paper with the fold to make. This guide tells you, the owner of this fork, how to make that PDF and which checks only you can make. It assumes that you know origami terms such as valley fold, petal fold and bird base.

The feature is on the local branch `cp-instructions`, in the worktree `~/Projects/github/ori-studio/.claude/worktrees/cp-instructions`. The `main` branch does not have it. Every relative link in this guide opens a file from that worktree.

## Words this guide uses

- **Plan.** The sequence of steps that the app finds for a crease pattern. The app first shows it as sentences, then draws it as pictures.
- **Finished form.** One way that the crease pattern can lie flat when it is folded. Some patterns have several, because their layers can stack in more than one order.
- **Known base.** A base with a stored sequence of steps: kite, blintz, preliminary, waterbomb, fish, bird or frog. Its stored steps include the standard collapse of a preliminary or waterbomb base.
- **Guided collapse.** One step that folds all remaining creases at the same time. The app uses it when it finds no move-by-move route. The app proves only the paper before and after this step.
- **Proved by replay.** The app folded the step with its fold engine and got the paper that the plan expected.

## Where the pictures are

The **Make instructions** dialog shows the plan as sentences. It has no pictures and no export. When you click **Diagram** at the bottom of the dialog, the app draws one picture for each step in the Diagram workspace. You export the PDF from the Diagram workspace.

## Files this guide uses

| Name in this guide | File |
| --- | --- |
| Kabuto | [tests/fixtures/flat-folder/kabuto.fold](../tests/fixtures/flat-folder/kabuto.fold) |
| Kabuto as a PDF page | [apps/web/src/cp-workspace/vector-import/\_\_fixtures\_\_/kabuto-rgb.pdf](../apps/web/src/cp-workspace/vector-import/__fixtures__/kabuto-rgb.pdf) |
| Crane | [~/Projects/github/flat-folder/examples/instagram/004_traditional_Crane.fold](../../../../../flat-folder/examples/instagram/004_traditional_Crane.fold) |
| Modern | [~/Projects/github/flat-folder/examples/instagram/232_luibobby_MLG_Glasses.fold](../../../../../flat-folder/examples/instagram/232_luibobby_MLG_Glasses.fold) (MLG Glasses, by Bobby Lui) |
| Frog-lily project | [tests/fixtures/cp-instructions/frog-lily.osf](../tests/fixtures/cp-instructions/frog-lily.osf) |
| Frog-lily steps in words | [tests/fixtures/cp-instructions/README.md](../tests/fixtures/cp-instructions/README.md), section "The steps" |

The crane and modern files are in a clone of [Flat-Folder](https://github.com/origamimagiro/flat-folder), outside this repository. If the folder `~/Projects/github/flat-folder` is missing, clone it:

```bash
git clone https://github.com/origamimagiro/flat-folder ~/Projects/github/flat-folder
```

## Start the app

1. Open a terminal in the worktree:

	```bash
	cd ~/Projects/github/ori-studio/.claude/worktrees/cp-instructions
	```

2. Start the dev server on port 5230:

	```bash
	DEV_SERVER_PORT=5230 scripts/dev-server.sh start
	```

3. Open `http://localhost:5230/` in your browser.
4. Click **Create a CP**. The crease pattern editor, Edit, opens with an empty sheet.
5. Open the **Crease Pattern** menu. Make sure that it has the item **Make Instructions…**.

If the menu has no **Make Instructions…**, port 5230 is in use by a server from another checkout. Run `DEV_SERVER_PORT=5230 scripts/dev-server.sh stop`, then do steps 2 to 5 again.

To start a check with an empty diagram, reload the page and click **Create a CP**.

## Make the PDF

1. Open the crease pattern:
	- For a `.fold`, `.cp`, `.ori` or `.orh` file, choose **File > Open...** and choose the file.
	- For a PDF, SVG or image file, do the steps in [Import a PDF, SVG or image](#import-a-pdf-svg-or-image). Then continue at step 3.
2. Choose **Crease Pattern > Make Instructions…**.
3. Click **Make instructions**.
4. If the **Layer order** dialog opens, click **Apply**. The dialog opens when the pattern has more than one finished form. **Apply** keeps the form that the dialog shows first. Use that form for every check in this guide, because the expected results below come from it.
5. Wait for the plan. While it waits, the dialog shows "Searching for moves" and then "Locating creases and replaying the sequence". The kabuto takes about 10 seconds, and the modern pattern about 3 minutes.
6. Read the status at the top of the plan. If the status is **Failed**, write down the reason that the dialog gives, and stop.
7. Scroll to the bottom of the dialog.
8. Under **Use this plan**, click **Diagram** one time.
9. Wait until "Diagram added" shows beside the button.
10. Close the dialog.
11. Click **Diagram workspace** in the column of icons at the left edge of the window. The steps show on pages.
12. In the side pane, click the **Page** tab, next to the **Step** tab.
13. In the **Diagram** section of the **Page** tab, type the model's name in **Title**. Without a title, the PDF says "Add a title".
14. In the **Layout** section, choose **Grid**. In a grid, every row reads from left to right. The default layout, **Flow**, turns back at the end of each row.
15. Click **Export…** at the top of the workspace.
16. In the **Export diagram** dialog, click **Export PDF**. Your browser asks where to save the file, or saves it in your Downloads folder.

A second click on **Diagram** adds a second copy of the steps after the first. If that happens, reload the page and start again.

### Import a PDF, SVG or image

1. Choose **File > Import crease pattern…**.
2. Click **Choose file…** and choose the file.
3. Wait for the **Line groups** list. Each group has a menu with the meaning that the app suggests: **Mountain**, **Valley**, **Border**, **Auxiliary**, **Unassigned crease** or **Ignore**.
4. If a suggested meaning is wrong, choose the correct one from its menu. For the kabuto PDF, every suggestion is correct.
5. Select **I have checked what each group of lines means**.
6. If the dialog says "Snapping would move points", choose **Keep as drawn**.
7. Click **Import**. The pattern opens in Edit, with a review bar.
8. Wait until **Continue** in the review bar is available. If it stays unavailable, the review bar gives the reason. For the kabuto PDF, **Continue** becomes available by itself.
9. Click **Continue**. The **Make instructions** dialog opens.

## What the plan and the PDF show

The plan's status is one of these:

- **Move by move**. Every fold is a proved move or a step of a known base.
- **Collapse, then moves**. A guided collapse, then proved moves.
- **Collapse only**. A guided collapse gives the finished model.
- **Failed**. The app found no plan.

Each step in the dialog has one of these labels:

- **Proved by replay**.
- **Guidance: only the start and end are proved**. A guided collapse has this label.
- **Judged by eye, not proved**. The app found no way to locate this crease by folding. In the PDF, this step ends in "(By eye)".

The PDF has these parts, in this order:

1. A title block, with a picture of the crease pattern and the folded model.
2. The creasing steps, in which you make a crease and unfold it. A picture shows the new crease as a dashed line, older creases as thin lines, and reference points as circles with letters.
3. The moves. A picture shows the paper before the move, with a valley or mountain line and a fold arrow. A turn-over symbol stands between two steps where you turn the paper over.
4. The finished model from the front, and then from the back.

These gaps are known and are not fixed:

- The creasing steps have no fold arrow.
- A move's caption names only the kind of fold, for example "Mountain fold."
- The title block says "Your name here" under **Author**. To change it, edit the credit in the **Title block** section of the **Page** tab.

## Checks to make

Nobody has made these checks yet. Keep your notes in one text file. For each problem, write the check number, the step number and what happened.

### 1. Fold the kabuto

1. Make the PDF from the kabuto.
2. Fold the kabuto from the PDF. Use plain paper, with no ruler and no printed crease pattern.

Expected: the status is **Move by move**, and the PDF has 21 numbered steps.

The check passes when you reach the kabuto. Note each step where you had to guess where the fold goes.

### 2. Fold the crane

1. Make the PDF from the crane.
2. Fold the crane from the PDF, with plain paper.

Expected: the status is **Move by move**, and the PDF has 24 numbered steps. Steps 1 to 6 say "Fold by eye along the line the picture shows." Step 11 is the standard collapse of a preliminary base, and steps 12 and 13 are petal folds. Steps 11 to 13 are the stored steps of the bird base, not a guided collapse.

The check passes when you reach the crane. Also note whether you could fold steps 1 to 6 by eye well enough to continue. A traditional crane needs no fold by eye, so these six steps are a defect, whatever your result.

### 3. Fold frog-lily from its stored sequence

The app made the frog-lily crease pattern itself, with its own fold engine, so it is weaker test data than a pattern from outside. This check confirms that the pattern folds on real paper. It does not use **Make Instructions**.

1. Choose **File > Open...** and open the frog-lily project.
2. Click **Fold workspace** in the column of icons at the left edge of the window.
3. Click the 54 numbered step cards in order, and fold paper along with them. The frog-lily README gives the same steps in words.

The check passes when the paper reaches the flat lily.

### 4. Look at each finished model

1. Open the PDFs from checks 1, 2 and 5.
2. Look at the last two pictures in each PDF. They show the finished model from the front and from the back.

The check passes when each finished model is the model that its designer intended.

### 5. Read the modern plan

1. Make the PDF from the modern pattern.
2. Read the guided collapse step and the moves after it.

Expected: the status is **Collapse, then moves**.

The check passes when you can follow the collapse from its pictures, and the moves after it are possible to fold.

### 6. Import a PDF page

1. Make the PDF from the kabuto as a PDF page. Start with [Import a PDF, SVG or image](#import-a-pdf-svg-or-image).

Expected: the status is **Move by move**.

The check passes when every step in the PDF has a picture.

Import from a scanned page or a photograph is not in these checks. It needs the crease pattern detector model, and the model is not on this computer.

## Stop the app

```bash
DEV_SERVER_PORT=5230 scripts/dev-server.sh stop
```
