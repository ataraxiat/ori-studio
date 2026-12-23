#!/usr/bin/env node
/**
 * Phase 0 of the crease-pattern instructions spec (docs/specs/2026-12-22-crease-pattern-instructions-design.md, 8.2):
 * what the app already does with the kabuto. Open tests/fixtures/flat-folder/kabuto.fold, plan its precreasing
 * sequence in References, pull every card into a Diagram, export the Diagram as a PDF, and record what came out.
 *
 *   scripts/dev-server.sh start
 *   node scripts/cp-instructions/kabuto-references-pdf.mjs [--url http://localhost:5224/]
 *
 * Writes artifacts/cp-instructions/phase0/kabuto-references.pdf, kabuto-references.json and two screenshots.
 * Headless only. Playwright's revision for the installed version may be missing from the cache; the script then
 * uses the newest chromium_headless_shell already in ~/Library/Caches/ms-playwright (set ORI_CHROMIUM to override).
 */
import { mkdir, readdir, stat, writeFile } from 'node:fs/promises';
import { existsSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { chromium } from 'playwright';

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const outDir = path.join(repoRoot, 'artifacts/cp-instructions/phase0');
const fixture = path.join(repoRoot, 'tests/fixtures/flat-folder/kabuto.fold');
const { values } = parseArgs({
  options: { url: { type: 'string', default: 'http://localhost:5224/' } },
});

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

await mkdir(outDir, { recursive: true });
const executablePath = await headlessShell();
const browser = await chromium.launch({ headless: true, executablePath });
const page = await browser.newPage({
  viewport: { width: 1440, height: 1000 },
  acceptDownloads: true,
});
const consoleErrors = [];
page.on('dialog', (d) => d.dismiss());
page.on('console', (m) => m.type() === 'error' && consoleErrors.push(m.text()));
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
await page.addInitScript(() => {
  delete window.showOpenFilePicker;
  delete window.showSaveFilePicker;
});

const summary = {
  fixture: path.relative(repoRoot, fixture),
  chromium: path.relative(os.homedir(), executablePath),
};
try {
  await page.goto(values.url, { waitUntil: 'networkidle' });
  await page.getByRole('button', { name: 'Create a CP' }).click();
  await page.waitForFunction(
    () => window.__treemakerWorkspaceStore?.getState().oristudioCpDocument
  );

  await page.evaluate(async () => {
    window.__commands = await import('/src/commands/menuActions.ts');
  });
  const chooser = page.waitForEvent('filechooser');
  await page.evaluate(() => void window.__commands.handleMenuAction('file.open'));
  await (await chooser).setFiles(fixture);
  await page.getByRole('button', { name: 'References workspace' }).click();
  await page.getByRole('tab', { name: 'Precreasing sequence' }).click();
  await page.getByRole('list', { name: 'Folding steps' }).waitFor({ timeout: 120000 });

  await page.getByRole('button', { name: 'Diagram workspace' }).click();
  await page.getByRole('button', { name: 'More ways to add steps' }).click();
  await page.getByRole('menuitem', { name: 'From References…' }).click();
  await page.getByRole('button', { name: 'Select all' }).click();
  const add = page.getByRole('button', { name: /^Add \d+ steps?$/ });
  summary.cardsSelected = Number((await add.innerText()).match(/\d+/)[0]);
  await add.click();
  await page.getByRole('dialog', { name: 'Add from References' }).waitFor({ state: 'hidden' });
  await page.waitForFunction(
    () => window.__treemakerWorkspaceStore.getState().diagram?.steps.length > 0
  );

  const entries = await page.evaluate(() =>
    window.__treemakerWorkspaceStore.getState().diagram.steps.map((s) => s.kind ?? 'step')
  );
  summary.diagramEntries = entries.length;
  summary.referencesSteps = entries.filter((k) => k === 'step').length;
  summary.turnOvers = entries.filter((k) => k === 'turn-over').length;
  await page.getByText(`Step ${summary.referencesSteps}`, { exact: true }).first().waitFor();
  await page.waitForTimeout(3000);
  await page.screenshot({ path: path.join(outDir, 'diagram-before-export.png') });

  await page.getByRole('button', { name: 'Export…' }).first().click();
  const dialog = page.getByRole('dialog', { name: 'Export diagram' });
  await dialog.waitFor();
  const pageCount = (await dialog.innerText()).match(/(\d+) pages?/);
  summary.diagramPages = pageCount ? Number(pageCount[1]) : null;
  await page.waitForTimeout(2000);
  await page.screenshot({ path: path.join(outDir, 'export-dialog.png') });
  const downloading = page.waitForEvent('download', { timeout: 120000 });
  await dialog.getByRole('button', { name: 'Export PDF' }).click();
  const download = await downloading;
  const pdfPath = path.join(outDir, 'kabuto-references.pdf');
  await download.saveAs(pdfPath);
  summary.suggestedFilename = download.suggestedFilename();
  summary.pdfPath = path.relative(repoRoot, pdfPath);
  summary.pdfBytes = (await stat(pdfPath)).size;
} catch (error) {
  summary.failure = String(error.message ?? error).split('\n')[0];
  await page.screenshot({ path: path.join(outDir, 'failure.png') }).catch(() => {});
  process.exitCode = 1;
} finally {
  summary.consoleErrors = consoleErrors;
  await writeFile(
    path.join(outDir, 'kabuto-references.json'),
    JSON.stringify(summary, null, 2) + '\n'
  );
  console.log(JSON.stringify(summary, null, 2));
  await browser.close();
}
