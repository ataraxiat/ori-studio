// @vitest-environment jsdom
import { describe, expect, it } from 'vitest';
import {
  candidatesOf,
  deriveImport,
  importBlock,
  INITIAL_CHOICES,
  reduceChoices,
  type ImportChoices,
} from './importSession';
import { readSvgVector } from './svgReader';
import { fixtureText, page as plainPage, stroke } from './testSupport';
import type { Corners } from './geometry';

const kabuto = readSvgVector(fixtureText('kabuto-styled.svg'));
const candidates = candidatesOf(kabuto);

describe('the import session', () => {
  it('follows the suggested route until the owner switches it, and keeps the suggestion to show', () => {
    const view = deriveImport(kabuto, candidates, INITIAL_CHOICES);
    expect(view.suggested).toMatchObject({ route: 'vector', reason: 'enough-lines' });
    expect(view.route).toBe('vector');

    const switched = reduceChoices(INITIAL_CHOICES, { type: 'switch-route', route: 'raster' });
    const after = deriveImport(kabuto, candidates, switched);
    expect(after.route).toBe('raster');
    expect(after.suggested.route).toBe('vector');
    expect(reduceChoices(switched, { type: 'switch-route', route: 'vector' }).route).toBe('vector');
  });

  it('suggests the picture route for a page with too few lines', () => {
    const sparse = plainPage([stroke([0, 0], [100, 0]), stroke([0, 0], [0, 100])]);
    const view = deriveImport(sparse, candidatesOf(sparse), INITIAL_CHOICES);
    expect(view.route).toBe('raster');
    expect(view.suggested.reason).toBe('too-few-lines');
  });

  it('starts every group on its suggested meaning, and the owner changes one', () => {
    const view = deriveImport(kabuto, candidates, INITIAL_CHOICES);
    expect(Object.values(view.meanings).sort()).toEqual(['border', 'mountain', 'valley']);
    const group = view.groups.find((g) => view.meanings[g.id] === 'mountain')!;
    const changed = reduceChoices(INITIAL_CHOICES, {
      type: 'set-meaning',
      group: group.id,
      meaning: 'valley',
    });
    expect(deriveImport(kabuto, candidates, changed).meanings[group.id]).toBe('valley');
  });

  it('asks for the meanings to be confirmed again after anything that could change them', () => {
    const confirmed = reduceChoices(INITIAL_CHOICES, { type: 'confirm', confirmed: true });
    expect(confirmed.confirmed).toBe(true);
    const box: Corners = [
      [10, 10],
      [200, 10],
      [200, 200],
      [10, 200],
    ];
    expect(reduceChoices(confirmed, { type: 'set-box', box })).toMatchObject({
      confirmed: false,
      box,
    });
    expect(
      reduceChoices(confirmed, { type: 'set-meaning', group: 'g', meaning: 'ignore' }).confirmed
    ).toBe(false);
    expect(reduceChoices(confirmed, { type: 'select-candidate', index: 0 }).confirmed).toBe(false);
    expect(reduceChoices(confirmed, { type: 'highlight', group: 'g' }).confirmed).toBe(true);
    expect(reduceChoices(confirmed, { type: 'reset' })).toEqual(INITIAL_CHOICES);
  });

  it('follows a dragged box and its strokes, and selecting an outline drops the drag', () => {
    const dragged: Corners = [
      [0, 0],
      [60, 0],
      [60, 60],
      [0, 60],
    ];
    const state: ImportChoices = reduceChoices(INITIAL_CHOICES, { type: 'set-box', box: dragged });
    const view = deriveImport(kabuto, candidates, state);
    expect(view.box).toBe(dragged);
    expect(view.strokes.length).toBeLessThan(
      deriveImport(kabuto, candidates, INITIAL_CHOICES).strokes.length
    );
    expect(reduceChoices(state, { type: 'select-candidate', index: 0 }).box).toBeNull();
  });
});

describe('importBlock', () => {
  const view = deriveImport(kabuto, candidates, INITIAL_CHOICES);
  const base = {
    route: 'vector' as const,
    rasterAvailable: true,
    groups: view.groups,
    meanings: view.meanings,
    confirmed: false,
    snapAsked: false,
    snapAnswered: false,
  };

  it('holds Import until the meanings are confirmed', () => {
    expect(importBlock(base)).toBe('confirm-meanings');
    expect(importBlock({ ...base, confirmed: true })).toBeNull();
  });

  it('holds Import until the snap is answered, when it was asked', () => {
    const asked = { ...base, confirmed: true, snapAsked: true };
    expect(importBlock(asked)).toBe('choose-snap');
    expect(importBlock({ ...asked, snapAnswered: true })).toBeNull();
  });

  it('holds Import when every group is ignored or there are none', () => {
    const ignored = Object.fromEntries(view.groups.map((g) => [g.id, 'ignore' as const]));
    expect(importBlock({ ...base, confirmed: true, meanings: ignored })).toBe('no-lines');
    expect(importBlock({ ...base, confirmed: true, groups: [] })).toBe('no-lines');
  });

  it('lets the picture route through when Detect is here, and refuses it when it is not', () => {
    expect(importBlock({ ...base, route: 'raster' })).toBeNull();
    expect(importBlock({ ...base, route: 'raster', rasterAvailable: false })).toBe(
      'raster-unavailable'
    );
  });
});
