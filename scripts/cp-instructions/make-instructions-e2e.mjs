#!/usr/bin/env node
/**
 * Make instructions, end to end, in a headless browser
 * (`implementation-plans/make-instructions.md`, section 8): bring a crease
 * pattern into Edit, choose Crease Pattern > Make Instructions, choose the form,
 * wait for the plan, build the Diagram, export it as a PDF and read the PDF back.
 *
 *   scripts/dev-server.sh start
 *   node scripts/cp-instructions/make-instructions-e2e.mjs --from fold [--file <pattern.fold>] [--name <stem>]
 *   node scripts/cp-instructions/make-instructions-e2e.mjs --from pdf [--file <page.pdf>]
 *   node scripts/cp-instructions/make-instructions-e2e.mjs --from fold --cancel
 *   node scripts/cp-instructions/make-instructions-e2e.mjs --from fold --stop --file <pattern.fold>
 *   scripts/dev-server.sh stop
 *
 * `--from fold` opens the file with File > Open (kabuto by default). `--from pdf`
 * goes through the Import crease pattern dialog, the review bar and Continue,
 * which opens Make instructions (`kabuto-rgb.pdf` by default). Several
 * finished forms open the Layer order dialog, whose Apply takes the order it
 * shows. `--cancel` makes a plan, then makes it again and presses Cancel
 * while the plan is being built: the record must be as it was and the
 * sequence worker gone. It builds no outputs. `--stop` presses Stop while a
 * move-search build searches: the plan must say `stopped` and still be built.
 *
 * Checks: a build without the move search says so, and its plan is a guided
 * collapse or a known base (spec 8.4); a build with it shows no such notice
 * and its plan did not fail; the plan's status is
 * shown before its steps; the Diagram is built; the exported PDF, read with the
 * pinned `pdfjs-dist`, holds every accuracy label of the creasing steps (the
 * precrease cards) and of the steps after them, as often as the plan has it. Writes
 * `<name>.json`, `<name>.pdf`, `<name>.txt` (the PDF's text) and screenshots to
 * `artifacts/cp-instructions/phase4/`.
 *
 * Headless always. Elements are found by role and name, never by a module class.
 * The browser is the newest chromium_headless_shell in the Playwright cache
 * unless ORI_CHROMIUM names another.
 */
import { mkdir, readdir, readFile, writeFile } from 'node:fs/promises';
import { existsSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { chromium } from 'playwright';
import { getDocument } from 'pdfjs-dist/legacy/build/pdf.mjs';

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const outDir = path.join(repoRoot, 'artifacts/cp-instructions/phase4');
const { values } = parseArgs({
  options: {
    url: { type: 'string', default: 'http://localhost:5224/' },
    from: { type: 'string', default: 'fold' },
    file: { type: 'string' },
    name: { type: 'string' },
    cancel: { type: 'boolean', default: false },
    stop: { type: 'boolean', default: false },
    'wait-ms': { type: 'string', default: '600000' },
  },
});
if (!['fold', 'pdf'].includes(values.from)) {
  console.error('--from is fold or pdf');
  process.exit(2);
}
const file = path.resolve(
  values.file ??
    (values.from === 'pdf'
      ? path.join(repoRoot, 'apps/web/src/cp-workspace/vector-import/__fixtures__/kabuto-rgb.pdf')
      : path.join(repoRoot, 'tests/fixtures/flat-folder/kabuto.fold'))
);
const name =
  values.name ??
  `${values.from}-${path.basename(file).replace(/\.[^.]+$/, '')}${values.cancel ? '-cancel' : ''}${values.stop ? '-stop' : ''}`;
const waitMs = Number(values['wait-ms']);

async function headlessShell() {
  if (process.env.ORI_CHROMIUM) return process.env.ORI_CHROMIUM;
  const own = chromium.executablePath();
  if (existsSync(own)) return own;
  const cache = path.join(os.homedir(), 'Library/Caches/ms-playwright');
  const dirs = (await readdir(cache))
    .filter((d) => d.startsWith('chromium_headless_shell-'))
    .sort((a, b) => Number(b.split('-')[1]) - Number(a.split('-')[1]));
  for (const dir of dirs) {
    const arch = (await readdir(path.join(cache, dir))).find((d) =>
      d.startsWith('chrome-headless-shell')
    );
    const exe = arch && path.join(cache, dir, arch, 'chrome-headless-shell');
    if (exe && existsSync(exe)) return exe;
  }
  throw new Error('no chromium_headless_shell in the Playwright cache');
}

const summary = { leg: name, from: values.from, file: path.relative(repoRoot, file), checks: [] };
const check = (ok, what) => {
  summary.checks.push({ ok: Boolean(ok), what });
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`);
};
const shot = async (page, stem) => {
  const at = path.join(outDir, `${name}-${stem}.png`);
  await page.screenshot({ path: at });
  (summary.screenshots ??= []).push(path.relative(repoRoot, at));
};

async function openFold(page) {
  const chooser = page.waitForEvent('filechooser');
  await page.evaluate(() => void window.__commands.handleMenuAction('file.open'));
  await (await chooser).setFiles(file);
  await page.waitForFunction(
    (before) =>
      window.__treemakerWorkspaceStore.getState().oristudioCpDocument?.loadSerial !== before,
    summary.blankSerial
  );
}

async function importPdf(page) {
  await page.evaluate(() => void window.__commands.handleMenuAction('file.importCreasePattern'));
  const dialog = page.getByRole('dialog', { name: 'Import crease pattern' });
  await dialog.waitFor();
  const chooser = page.waitForEvent('filechooser');
  await dialog.getByRole('button', { name: 'Choose file…' }).click();
  await (await chooser).setFiles(file);
  await dialog.getByRole('list', { name: 'Line groups' }).waitFor({ timeout: 180000 });
  await page.waitForFunction(() => {
    const note = document.querySelector('[data-part="clean-up-report"]');
    const checking = document
      .querySelector('[data-part="exactness"]')
      ?.textContent?.startsWith('Checking');
    return note && !checking;
  });
  const exactness = await dialog
    .locator('[data-part="exactness"]')
    .innerText()
    .catch(() => '');
  await dialog.getByRole('checkbox', { name: /checked what each group/ }).check();
  if (/Snapping would move/.test(exactness)) {
    await dialog.getByRole('radio', { name: 'Keep as drawn' }).click();
  }
  await shot(page, 'import-dialog');
  await dialog.getByRole('button', { name: 'Import', exact: true }).click();
  await dialog.waitFor({ state: 'hidden', timeout: 60000 });
  const review = page.locator('[data-import-review]');
  await review.waitFor({ timeout: 60000 });
  const proceed = review.getByRole('button', { name: 'Continue' });
  for (let waited = 0; !(await proceed.isEnabled()) && waited < 120000; waited += 500) {
    await page.waitForTimeout(500);
  }
  await shot(page, 'review');
  summary.review = await review.innerText();
  check(await proceed.isEnabled(), 'the review lets the pattern continue');
  await proceed.click();
  const opened = await page
    .getByRole('dialog', { name: 'Make instructions' })
    .waitFor({ timeout: 30000 })
    .then(() => true)
    .catch(() => false);
  check(opened, 'Continue opens Make instructions');
}

/** Choose the form: the Layer order dialog's Apply, the first of the list, or nothing for one form. */
async function chooseForm(page, dialog) {
  const layer = page.getByRole('dialog', { name: 'Layer order' });
  const list = dialog.getByRole('region', { name: 'Choose the finished form' });
  const progress = dialog.getByRole('status');
  const searching = dialog.locator('[data-stage="searching"], [data-stage="building"]');
  const plan = dialog.locator('section[data-status]');
  const seen = await Promise.race([
    layer.waitFor({ timeout: waitMs }).then(() => 'layer-order'),
    list.waitFor({ timeout: waitMs }).then(() => 'list'),
    searching.waitFor({ timeout: waitMs }).then(() => 'one-form'),
    plan.waitFor({ timeout: waitMs }).then(() => 'one-form'),
  ]);
  summary.choice = seen;
  if (seen === 'layer-order') {
    await layer.getByRole('button', { name: 'Apply' }).waitFor({ timeout: 120000 });
    await page.waitForTimeout(1500);
    await shot(page, 'layer-order');
    await layer.getByRole('button', { name: 'Apply' }).click();
    await layer.waitFor({ state: 'hidden', timeout: 60000 });
  } else if (seen === 'list') {
    await shot(page, 'listed-forms');
    await list.getByRole('button', { name: 'Use form 1' }).click();
  }
  return progress;
}

/** In the page: the record of the open pattern, and every label its plan carries. */
function planOfRecord() {
  return (async () => {
    const records = await import('/src/cp-workspace/instructions/instructionsRecordStore.ts');
    const wording = await import('/src/cp-workspace/instructions/stepWording.ts');
    const shown = await import('/src/cp-workspace/instructions/instructionSteps.ts');
    const serial = window.__treemakerWorkspaceStore.getState().oristudioCpDocument.loadSerial;
    const record = records.instructionsRecordOf(serial);
    if (!record) return null;
    const { plan } = record;
    const stepLabels = plan.steps
      .filter((step) => step.kind.kind !== 'precrease')
      .map((step) => step.label)
      .filter(Boolean);
    const creasingLabels = (plan.creasing?.steps ?? [])
      .map((step) => wording.howLabel(step.how))
      .filter(Boolean);
    return {
      status: plan.status,
      stopReason: plan.summary.stop_reason,
      steps: plan.steps.length,
      shownSteps: shown.instructionSteps(plan).length,
      hasOrder: plan.steps.some((step) => step.kind.kind === 'guided_collapse' && step.kind.order),
      kinds: [...new Set(plan.steps.map((step) => step.kind.kind))],
      creasingSteps: plan.creasing?.steps.length ?? 0,
      stepLabels,
      creasingLabels,
      foldDraft:
        'refused' in record.foldDraft ? record.foldDraft : { steps: record.foldDraft.steps.length },
      built: record.built.map((output) => output.kind),
      moveSearch: record.madeWith.moveSearch,
    };
  })();
}

/** In the page: the open pattern's record as JSON, to compare before and after a cancelled run. */
function recordJson() {
  return (async () => {
    const records = await import('/src/cp-workspace/instructions/instructionsRecordStore.ts');
    const serial = window.__treemakerWorkspaceStore.getState().oristudioCpDocument.loadSerial;
    return JSON.stringify(records.instructionsRecordOf(serial));
  })();
}

const sequenceWorkers = (page) =>
  page.workers().filter((worker) => worker.url().includes('sequenceWorker'));

/** Make again, then Cancel while the plan is being built: the record stays as it was and the worker ends. */
async function cancelWhileBuilding(page, dialog) {
  const before = await page.evaluate(recordJson);
  await dialog.getByRole('button', { name: 'Make again', exact: true }).click();
  await chooseForm(page, dialog);
  await dialog.locator('[data-stage="building"]').waitFor({ timeout: waitMs });
  summary.workersWhileBuilding = sequenceWorkers(page).length;
  await shot(page, 'building');
  await dialog.getByRole('button', { name: 'Cancel', exact: true }).click();
  await dialog
    .getByRole('status')
    .filter({ has: page.locator('[data-stage]') })
    .waitFor({
      state: 'detached',
      timeout: 30000,
    })
    .catch(() => {});
  await dialog.locator('[data-stage]').waitFor({ state: 'detached', timeout: 30000 });
  for (let waited = 0; sequenceWorkers(page).length > 0 && waited < 10000; waited += 250) {
    await page.waitForTimeout(250);
  }
  summary.workersAfterCancel = sequenceWorkers(page).length;
  await shot(page, 'cancelled');
  check(summary.workersWhileBuilding > 0, 'a sequence worker was building the plan');
  check((await page.evaluate(recordJson)) === before, 'the previous record is unchanged');
  check(summary.workersAfterCancel === 0, 'Cancel ended the sequence worker');
  check(
    (await dialog.locator('section[data-status]').getAttribute('data-status')) ===
      summary.plan.status,
    'the dialog still shows the previous plan'
  );
}

async function pdfText(pdfPath) {
  const data = new Uint8Array(await readFile(pdfPath));
  const pdf = await getDocument({ data, useSystemFonts: false, isEvalSupported: false }).promise;
  const pages = [];
  for (let i = 1; i <= pdf.numPages; i += 1) {
    const content = await (await pdf.getPage(i)).getTextContent();
    pages.push(content.items.map((item) => ('str' in item ? item.str : '')).join(' '));
  }
  return { pages: pdf.numPages, text: pages.join('\n') };
}

const occurrences = (haystack, needle) => {
  const squash = (s) => s.replace(/\s+/g, '');
  const h = squash(haystack);
  const n = squash(needle);
  let count = 0;
  for (let at = h.indexOf(n); at >= 0; at = h.indexOf(n, at + n.length)) count += 1;
  return count;
};

await mkdir(outDir, { recursive: true });
const executablePath = await headlessShell();
const browser = await chromium.launch({ headless: true, executablePath });
const consoleErrors = [];
const page = await browser.newPage({
  viewport: { width: 1440, height: 1000 },
  acceptDownloads: true,
});
await page.route(/^https?:\/\/(?!localhost|127\.0\.0\.1)/, (route) => route.abort());
page.on('dialog', (d) => d.dismiss());
page.on(
  'console',
  (m) => m.type() === 'error' && !m.text().includes('ERR_FAILED') && consoleErrors.push(m.text())
);
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
await page.addInitScript(() => {
  delete window.showOpenFilePicker;
  delete window.showSaveFilePicker;
});

async function leg() {
  await page.goto(values.url, { waitUntil: 'networkidle' });
  await page.getByRole('button', { name: 'Create a CP' }).click();
  await page.waitForFunction(
    () => window.__treemakerWorkspaceStore?.getState().oristudioCpDocument
  );
  await page.evaluate(async () => {
    window.__commands = await import('/src/commands/menuActions.ts');
  });
  summary.blankSerial = await page.evaluate(
    () => window.__treemakerWorkspaceStore.getState().oristudioCpDocument.loadSerial
  );
  if (values.from === 'pdf') await importPdf(page);
  else await openFold(page);
  await shot(page, 'edit');

  const dialog = page.getByRole('dialog', { name: 'Make instructions' });
  if (!(await dialog.isVisible()))
    await page.evaluate(() => void window.__commands.handleMenuAction('cp.makeInstructions'));
  await dialog.waitFor();
  const make = dialog.getByRole('button', { name: 'Make instructions', exact: true });
  await make.waitFor({ timeout: 30000 });
  await make.click();

  const notice = dialog.getByText('This build does not search for named moves.', { exact: false });
  await notice.waitFor({ timeout: 30000 }).catch(() => {});
  summary.noMoveSearchNotice = await notice.count();

  const started = Date.now();
  await chooseForm(page, dialog);
  if (values.stop) {
    await dialog.locator('[data-stage="searching"]').waitFor({ timeout: waitMs });
    await page.waitForTimeout(2000);
    await shot(page, 'searching');
    await dialog.getByRole('button', { name: 'Stop', exact: true }).click();
  }
  const planSection = dialog.locator('section[data-status]');
  await planSection.waitFor({ timeout: waitMs });
  summary.planMs = Date.now() - started;
  await page.waitForTimeout(500);
  await shot(page, 'plan');

  summary.statusShown = await planSection.getAttribute('data-status');
  summary.statusTitle = await planSection.getByRole('heading').innerText();
  const stepsHeading = dialog.getByRole('heading', { name: 'Steps' });
  const order = (await stepsHeading.count())
    ? await page.evaluate(() => {
        const status = document.querySelector('section[data-status]');
        const steps = document.getElementById('instructions-steps-heading');
        return Boolean(status.compareDocumentPosition(steps) & Node.DOCUMENT_POSITION_FOLLOWING);
      })
    : false;
  check(order, 'the plan’s status is shown before its steps');
  summary.rows = await dialog.locator('ol li[data-proof]').count();
  summary.plan = await page.evaluate(planOfRecord);
  check(summary.plan !== null, 'the run kept a record of its plan');
  check(summary.plan?.status === summary.statusShown, 'the dialog shows the plan’s own status');
  check(
    summary.rows === summary.plan?.shownSteps,
    'the dialog lists every step the Diagram shows: each crease once, then the steps after them'
  );
  const searched = summary.plan?.moveSearch === true;
  check(
    summary.noMoveSearchNotice === (searched ? 0 : 1),
    searched
      ? 'a build that searches for named moves shows no notice that it does not'
      : 'the dialog says named moves are not available in this build'
  );
  check(
    searched
      ? summary.plan?.status !== 'failed'
      : summary.plan?.status === 'collapse_only' ||
          (summary.plan?.status === 'move_by_move' && !summary.plan.kinds.includes('move')),
    searched
      ? `the plan did not fail (${summary.plan?.status}: ${summary.plan?.kinds.join(', ')})`
      : `the plan is a guided collapse or a known base (${summary.plan?.status}: ${summary.plan?.kinds.join(', ')})`
  );
  if (values.stop) {
    check(
      summary.plan?.stopReason === 'stopped',
      `Stop ends the search and keeps what it found (stop reason ${summary.plan?.stopReason})`
    );
  }
  if (values.cancel) {
    await cancelWhileBuilding(page, dialog);
    return;
  }

  await dialog.getByRole('button', { name: 'Diagram', exact: true }).click();
  const added = dialog.getByText('Diagram added', { exact: true });
  const refused = dialog.getByRole('alert');
  summary.diagramOutcome = await Promise.race([
    added.waitFor({ timeout: 300000 }).then(() => 'added'),
    refused.waitFor({ timeout: 300000 }).then(() => 'refused'),
  ]);
  summary.afterDiagram = (await dialog.innerText()).split('\n').slice(-6).join(' | ');
  summary.plan = await page.evaluate(planOfRecord);
  await shot(page, 'diagram-built');
  check(summary.plan?.built.includes('diagram'), 'the Diagram was built');
  summary.diagramEntries = await page.evaluate(
    () => window.__treemakerWorkspaceStore.getState().diagram?.steps.length ?? 0
  );

  await page.keyboard.press('Escape');
  await dialog.waitFor({ state: 'hidden', timeout: 10000 }).catch(() => {});
  await page.getByRole('button', { name: 'Diagram workspace' }).click();
  await page.waitForTimeout(3000);
  await shot(page, 'diagram');
  await page.getByRole('button', { name: 'Export…' }).first().click();
  const exporting = page.getByRole('dialog', { name: 'Export diagram' });
  await exporting.waitFor();
  const downloading = page.waitForEvent('download', { timeout: 300000 });
  await exporting.getByRole('button', { name: 'Export PDF' }).click();
  const download = await downloading;
  const pdfPath = path.join(outDir, `${name}.pdf`);
  await download.saveAs(pdfPath);
  summary.pdf = path.relative(repoRoot, pdfPath);

  const read = await pdfText(pdfPath);
  await writeFile(path.join(outDir, `${name}.txt`), read.text);
  summary.pdfPages = read.pages;
  summary.pdfText = path.relative(repoRoot, path.join(outDir, `${name}.txt`));
  const wanted = new Map();
  for (const label of [...summary.plan.stepLabels, ...summary.plan.creasingLabels])
    wanted.set(label, (wanted.get(label) ?? 0) + 1);
  summary.labels = [...wanted].map(([label, inPlan]) => ({
    label,
    inPlan,
    inPdf: occurrences(read.text, label),
  }));
  check(read.text.trim().length > 0, 'the PDF has text');
  if (summary.plan.hasOrder) {
    check(
      occurrences(
        read.text,
        'Suggested order. The areas fold together, so expect to move between them.'
      ) === 1,
      'the PDF says the working order is only a suggestion, once'
    );
    check(
      occurrences(read.text, 'The finished model, seen from the back.') === 1,
      'the PDF ends with the finished model seen from the back'
    );
  }
  for (const { label, inPlan, inPdf } of summary.labels)
    check(inPdf >= inPlan, `“${label}”: ${inPlan} in the plan, ${inPdf} in the PDF`);
}

try {
  await leg();
} catch (error) {
  summary.failure = String(error.message ?? error).split('\n')[0];
  console.log(`FAIL ${summary.failure}`);
  await shot(page, 'failure').catch(() => {});
} finally {
  summary.consoleErrors = consoleErrors;
  await writeFile(path.join(outDir, `${name}.json`), JSON.stringify(summary, null, 2) + '\n');
  await browser.close();
}

const failed = summary.checks.filter((c) => !c.ok).length + (summary.failure ? 1 : 0);
console.log(
  `${name}: ${failed === 0 ? 'passed' : `${failed} failed`} (${path.relative(repoRoot, outDir)}/${name}.json)`
);
process.exit(failed === 0 ? 0 : 1);
