#!/usr/bin/env node
/**
 * Phase 5 and 6 of the crease-pattern instructions spec (docs/specs/2026-12-22-crease-pattern-instructions-design.md,
 * 7.1 to 7.6): import a crease pattern from a PDF, an SVG and a scan through the Import crease pattern dialog, and
 * check where each lands.
 *
 *   scripts/dev-server.sh start
 *   node scripts/cp-instructions/import-check.mjs [--url http://localhost:5224/]
 *   scripts/dev-server.sh stop
 *
 * kabuto-rgb.pdf and kabuto-styled.svg (turned 20 degrees, meaning from dashes alone) are read as vectors and must
 * reach Edit with the source picture under the creases. Alignment is measured from the pixels: sample points along
 * the imported creases and look them up in the underlay's raster. Dashed lines leave gaps, so the share of samples
 * with ink is compared, not required to be whole: the same samples moved off by 3% of the paper must find much
 * less. scan.pdf is a scan, so it must reach Detect CP from Image with the page.
 * Writes screenshots and import-check.json to artifacts/cp-instructions/phase5/. Headless only; the browser is the
 * newest chromium_headless_shell in the Playwright cache unless ORI_CHROMIUM names another.
 */
import { mkdir, readdir, writeFile } from 'node:fs/promises';
import { existsSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { chromium } from 'playwright';

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const outDir = path.join(repoRoot, 'artifacts/cp-instructions/phase5');
const fixtures = path.join(repoRoot, 'apps/web/src/cp-workspace/vector-import/__fixtures__');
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

/** In the page: how much of each crease has ink under it in the underlay, and how much with the samples moved off. */
function measureAlignment() {
  const state = window.__treemakerWorkspaceStore.getState();
  const underlay = state.oristudioCpAnnotations.find((a) => a.kind === 'image');
  const lines = state.oristudioCpDocument.document.crease_pattern.line_segments;
  if (!underlay) return { error: 'no underlay annotation' };
  return new Promise((resolve) => {
    const image = new Image();
    image.onload = () => {
      const canvas = document.createElement('canvas');
      canvas.width = image.naturalWidth;
      canvas.height = image.naturalHeight;
      const ctx = canvas.getContext('2d', { willReadFrequently: true });
      ctx.drawImage(image, 0, 0);
      const left = underlay.center.x - underlay.width / 2;
      const top = underlay.center.y - underlay.height / 2;
      const xs = lines.flatMap((l) => [l.a.x, l.b.x]);
      const ys = lines.flatMap((l) => [l.a.y, l.b.y]);
      const paper = Math.max(Math.max(...xs) - Math.min(...xs), Math.max(...ys) - Math.min(...ys));
      const ink = (x, y) => {
        const px = Math.round(((x - left) / underlay.width) * canvas.width);
        const py = Math.round(((y - top) / underlay.height) * canvas.height);
        for (let dx = -2; dx <= 2; dx += 1) {
          for (let dy = -2; dy <= 2; dy += 1) {
            const [r, g, b] = ctx.getImageData(px + dx, py + dy, 1, 1).data;
            if (r + g + b < 600) return true;
          }
        }
        return false;
      };
      const share = (shift) => {
        let hit = 0;
        let total = 0;
        for (const l of lines) {
          if (l.color === 'Black0') continue;
          for (let i = 1; i < 12; i += 1) {
            const t = i / 12;
            total += 1;
            if (ink(l.a.x + (l.b.x - l.a.x) * t + shift, l.a.y + (l.b.y - l.a.y) * t + shift))
              hit += 1;
          }
        }
        return total === 0 ? 0 : hit / total;
      };
      resolve({
        image: [canvas.width, canvas.height],
        inkUnderCreases: share(0),
        inkWhenShifted: share(0.03 * paper),
        creases: lines.filter((l) => l.color !== 'Black0').length,
        locked: underlay.locked,
        opacity: underlay.opacity,
      });
    };
    image.onerror = () => resolve({ error: 'the underlay did not decode' });
    image.src = underlay.src;
  });
}

await mkdir(outDir, { recursive: true });
const executablePath = await headlessShell();
const browser = await chromium.launch({ headless: true, executablePath });
const consoleErrors = [];
const summary = { chromium: path.relative(os.homedir(), executablePath), fixtures: {} };

async function freshPage() {
  const page = await browser.newPage({ viewport: { width: 1440, height: 1000 } });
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
  await page.goto(values.url, { waitUntil: 'networkidle' });
  await page.getByRole('button', { name: 'Create a CP' }).click();
  await page.waitForFunction(
    () => window.__treemakerWorkspaceStore?.getState().oristudioCpDocument
  );
  await page.evaluate(async () => {
    window.__commands = await import('/src/commands/menuActions.ts');
  });
  return page;
}

async function openAndChoose(page, name) {
  await page.evaluate(() => void window.__commands.handleMenuAction('file.importCreasePattern'));
  const dialog = page.getByRole('dialog', { name: 'Import crease pattern' });
  await dialog.waitFor();
  const chooser = page.waitForEvent('filechooser');
  await dialog.getByRole('button', { name: 'Choose file…' }).click();
  await (await chooser).setFiles(path.join(fixtures, name));
  return dialog;
}

async function importVector(name, stem) {
  const result = { fixture: name };
  summary.fixtures[name] = result;
  const page = await freshPage();
  try {
    const dialog = await openAndChoose(page, name);
    await dialog.getByRole('list', { name: 'Line groups' }).waitFor({ timeout: 60000 });
    await page.waitForFunction(() => {
      const note = document.querySelector('[data-part="clean-up-report"]');
      const checking = document
        .querySelector('[data-part="exactness"]')
        ?.textContent?.startsWith('Checking');
      return note && !checking;
    });
    result.route = await dialog.locator('[data-part="route-reason"]').innerText();
    result.groups = await dialog
      .getByRole('list', { name: 'Line groups' })
      .getByRole('listitem')
      .count();
    result.cleanUp = await dialog.locator('[data-part="clean-up-report"]').innerText();
    result.exactness = await dialog
      .locator('[data-part="exactness"]')
      .innerText()
      .catch(() => null);
    await page.waitForTimeout(1500);
    await page.screenshot({ path: path.join(outDir, `${stem}-dialog.png`) });

    const importButton = dialog.getByRole('button', { name: 'Import', exact: true });
    result.importDisabledBeforeConfirm = await importButton.isDisabled();
    await dialog.getByRole('checkbox', { name: /checked what each group/ }).check();
    if (result.exactness && /Snapping would move/.test(result.exactness)) {
      result.snapAsked = true;
      await dialog.getByRole('radio', { name: 'Keep as drawn' }).click();
    }
    await importButton.click();
    await dialog.waitFor({ state: 'hidden', timeout: 60000 });
    await page.locator('[data-import-review]').waitFor({ timeout: 60000 });
    await page.waitForTimeout(2500);

    result.alignment = await page.evaluate(measureAlignment);
    result.review = await page.locator('[data-import-review]').innerText();
    await page
      .getByRole('button', { name: 'Fit' })
      .click()
      .catch(() => {});
    await page.screenshot({ path: path.join(outDir, `${stem}-edit.png`) });

    await page.getByRole('button', { name: 'Hide the source picture' }).click();
    result.hiddenAfterToggle = await page.evaluate(
      () =>
        window.__treemakerWorkspaceStore
          .getState()
          .oristudioCpAnnotations.find((a) => a.kind === 'image').hidden
    );
    await page.getByRole('button', { name: 'Show the source picture' }).click();

    if (stem === 'kabuto-rgb') {
      const counts = () =>
        page.evaluate(() => {
          const s = window.__treemakerWorkspaceStore.getState();
          return [
            s.oristudioCpAnnotations.length,
            s.oristudioCpDocument.document.crease_pattern.line_segments.length,
          ];
        });
      result.beforeUndo = await counts();
      await page.evaluate(() => void window.__commands.handleMenuAction('edit.undo'));
      await page.waitForTimeout(800);
      result.afterFirstUndo = await counts();
      await page.evaluate(() => void window.__commands.handleMenuAction('edit.undo'));
      await page.waitForTimeout(800);
      result.afterSecondUndo = await counts();
    }
    result.ok =
      result.alignment.inkUnderCreases >= 0.55 &&
      result.alignment.inkWhenShifted < result.alignment.inkUnderCreases * 0.6 &&
      result.alignment.locked === true;
  } catch (error) {
    result.failure = String(error.message ?? error).split('\n')[0];
    await page.screenshot({ path: path.join(outDir, `${stem}-failure.png`) }).catch(() => {});
    process.exitCode = 1;
  } finally {
    await page.close();
  }
}

async function scanToDetector() {
  const name = 'scan.pdf';
  const result = { fixture: name };
  summary.fixtures[name] = result;
  const page = await freshPage();
  try {
    const dialog = await openAndChoose(page, name);
    await dialog.locator('[data-part="route-reason"]').waitFor({ timeout: 60000 });
    result.route = await dialog.locator('[data-part="route-reason"]').innerText();
    await page.waitForTimeout(1500);
    await page.screenshot({ path: path.join(outDir, 'scan-dialog.png') });
    await dialog.getByRole('button', { name: 'Open in Detect CP from Image' }).click();
    await page.locator('[data-testid="cp-detect-rights"]').waitFor({ timeout: 60000 });
    await page.waitForTimeout(1500);
    result.detectorImage = await page.evaluate(() => {
      const img = document.querySelector('[role="dialog"] img, .cp-detect-modal img');
      return img ? { naturalWidth: img.naturalWidth, naturalHeight: img.naturalHeight } : null;
    });
    result.detectorText = (await page.locator('.cp-detect-modal').first().innerText()).slice(
      0,
      400
    );
    await page.screenshot({ path: path.join(outDir, 'scan-detect.png') });
    result.ok = result.detectorImage !== null;
  } catch (error) {
    result.failure = String(error.message ?? error).split('\n')[0];
    await page.screenshot({ path: path.join(outDir, 'scan-failure.png') }).catch(() => {});
    process.exitCode = 1;
  } finally {
    await page.close();
  }
}

try {
  await importVector('kabuto-rgb.pdf', 'kabuto-rgb');
  await importVector('kabuto-styled.svg', 'kabuto-styled');
  await scanToDetector();
} finally {
  summary.consoleErrors = consoleErrors;
  await writeFile(path.join(outDir, 'import-check.json'), JSON.stringify(summary, null, 2) + '\n');
  console.log(JSON.stringify(summary, null, 2));
  await browser.close();
}
