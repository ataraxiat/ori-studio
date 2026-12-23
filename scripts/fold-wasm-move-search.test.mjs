/**
 * The fold-wasm build has named moves exactly when the sequencer's default
 * does (`implementation-plans/make-instructions.md`, section 1).
 *
 * `oristudio-sequence` decides by its `move-search` feature whether a plan
 * may name moves. The spec 8.3 decision chose guided-collapse-only mode, so
 * the feature is off by default. `oristudio-fold-wasm` depends on it with
 * `default-features = false`, so the browser build has the feature only when
 * `build:oristudio-fold-wasm` passes it. The app reads the mode from the build
 * (`sequenceCapabilities().moveSearch`), so a flag that drifts from the
 * default ships the other mode without a word.
 *
 * Run with `npm run test:scripts`, which CI's web-client job also runs.
 */
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import { planUnits } from './wasm-bridges.mjs';

const read = (relative) => readFileSync(new URL(`../${relative}`, import.meta.url), 'utf8');

/** The features in `[features]`'s `default = [...]` of a Cargo manifest. */
function defaultFeatures(manifest) {
  const section = manifest.split(/^\[/m).find((part) => part.startsWith('features]'));
  const list = section?.match(/^default\s*=\s*\[([^\]]*)\]/m)?.[1];
  assert.ok(list !== undefined, 'the manifest has a [features] default list');
  return [...list.matchAll(/"([^"]+)"/g)].map((match) => match[1]);
}

/** The features a `wasm-pack build … -- <cargo args>` command passes to cargo. */
function cargoFeatures(command) {
  const cargo = command.split(' -- ')[1] ?? '';
  const features = cargo.match(/--features[ =](\S+)/)?.[1] ?? '';
  return features.split(',').filter(Boolean);
}

const scripts = JSON.parse(read('apps/web/package.json')).scripts;
const FOLD_WASM = 'build:oristudio-fold-wasm';

test('the fold-wasm build passes move-search exactly when the sequencer defaults to it', () => {
  const byDefault = defaultFeatures(read('crates/oristudio-sequence/Cargo.toml')).includes(
    'move-search'
  );
  const built = cargoFeatures(scripts[FOLD_WASM]).includes('move-search');
  assert.equal(
    built,
    byDefault,
    `oristudio-sequence's default ${byDefault ? 'has' : 'lacks'} move-search, ` +
      `but ${FOLD_WASM} ${built ? 'passes' : 'does not pass'} it`
  );
});

test('the fold-wasm build is still a unit the wasm cache can read', () => {
  const unit = planUnits(scripts).find((candidate) => candidate.name === FOLD_WASM);
  assert.ok(unit, `${FOLD_WASM} is a unit of build:wasm`);
  assert.deepEqual(unit.crateDirs, ['crates/oristudio-fold-wasm']);
  assert.deepEqual(unit.outputs, ['apps/web/src/generated/oristudio-fold-wasm']);
});

test('reads the flag from the cargo arguments only', () => {
  assert.deepEqual(cargoFeatures('wasm-pack build x --out-dir y -- --features a,b'), ['a', 'b']);
  assert.deepEqual(cargoFeatures('wasm-pack build x --out-dir y'), []);
  assert.deepEqual(
    defaultFeatures('[package]\nname = "x"\n\n[features]\ndefault = ["a"]\nb = []\n'),
    ['a']
  );
});
