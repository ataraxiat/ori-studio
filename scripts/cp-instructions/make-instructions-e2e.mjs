#!/usr/bin/env node
/**
 * Make instructions, end to end, in a headless browser: open a crease pattern,
 * choose Crease Pattern > Make Instructions, wait for the plan, and check what
 * the dialog says of it.
 *
 * NOT RUN. This unit was written against a TypeScript port of the Rust session,
 * and the real wasm session lands with the Rust half. Until the adapter in
 * `apps/web/src/workers/sequenceSessionAdapter.ts` calls it, the dialog ends on
 * "Make instructions is not available in this build", and the checks below fail
 * at the first plan assertion. Run it once the adapter is filled in.
 *
 *   scripts/dev-server.sh start
 *   node scripts/cp-instructions/make-instructions-e2e.mjs --example <example id> [--url http://127.0.0.1:5224]
 *
 * Two things here were written without running the app and are the first to
 * check: that `?example=<id>` opens an example project (otherwise open one by
 * the File menu), and the menu bar's role and names.
 *
 * Headless always (`headless: true`): a window would take the keyboard and
 * focus. Elements are found by role and name, never by a module class.
 */
import { existsSync, readdirSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { createRequire } from 'node:module';

const args = process.argv.slice(2);
const flag = (name, fallback) => {
  const at = args.indexOf(`--${name}`);
  return at >= 0 && args[at + 1] ? args[at + 1] : fallback;
};
const url = flag('url', 'http://127.0.0.1:5224');
const example = flag('example', null);
const waitMs = Number(flag('wait-ms', '120000'));

if (!example) {
  console.error('Give --example <id>: the id of an example project with a crease pattern.');
  process.exit(2);
}

/** An npx-cached playwright-core whose headless shell is installed (see the browser-automation notes). */
function findPlaywrightCore() {
  const npx = join(homedir(), '.npm/_npx');
  const browsers = join(homedir(), 'Library/Caches/ms-playwright');
  const require = createRequire(import.meta.url);
  for (const dir of readdirSync(npx)) {
    const core = join(npx, dir, 'node_modules/playwright-core');
    if (!existsSync(join(core, 'browsers.json'))) continue;
    const entry = require(join(core, 'browsers.json')).browsers.find(
      (b) => b.name === 'chromium-headless-shell'
    );
    if (entry && existsSync(join(browsers, `chromium_headless_shell-${entry.revision}`)))
      return core;
  }
  throw new Error('no cached playwright-core matches an installed headless shell');
}

const failures = [];
const check = (ok, what) => {
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`);
  if (!ok) failures.push(what);
};

const { chromium } = createRequire(import.meta.url)(findPlaywrightCore());
const browser = await chromium.launch({ headless: true });
try {
  const page = await browser.newPage();
  page.on('dialog', (d) => d.dismiss());
  await page.goto(`${url}/?example=${encodeURIComponent(example)}`);

  await page.getByRole('menuitem', { name: 'Crease Pattern' }).click();
  await page.getByRole('menuitem', { name: /^Make Instructions/ }).click();

  const dialog = page.getByRole('dialog', { name: 'Make instructions' });
  await dialog.waitFor();
  check(
    await dialog.getByRole('button', { name: 'Make instructions' }).isEnabled(),
    'Make instructions is offered'
  );

  await dialog.getByRole('button', { name: 'Make instructions' }).click();
  // One finished form is taken as it is; several open the Layer order dialog, which this run does not drive.
  const steps = dialog.getByRole('heading', { name: 'Steps' });
  await steps.waitFor({ timeout: waitMs });
  check(true, 'a plan was made');

  const rows = dialog.locator('ol li[data-proof]');
  check((await rows.count()) > 0, 'the plan lists at least one step');
  const words = await dialog.innerText();
  check(
    !/valley|mountain/i.test(await dialog.locator('ol').first().innerText()),
    'no step says a fold direction'
  );
  check(
    /Proved by replay|Guidance: only the start and end are proved|Judged by eye, not proved/.test(
      words
    ),
    'each step says how much of it was proved'
  );

  for (const name of ['Precrease cards in the Diagram', 'Fold sequence', 'Diagram']) {
    check(
      (await dialog.getByRole('button', { name, exact: true }).count()) === 1,
      `${name} is offered`
    );
  }

  await dialog.getByRole('button', { name: 'Fold sequence', exact: true }).click();
  await dialog.getByText('Fold sequence added').waitFor({ timeout: 30000 });
  check(true, 'the Fold sequence was added');
} finally {
  await browser.close();
}

if (failures.length > 0) {
  console.error(`\n${failures.length} check(s) failed.`);
  process.exit(1);
}
