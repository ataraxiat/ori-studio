import { describe, expect, it } from 'vitest';
import type { Corners } from './geometry';
import { dashClassOf, groupStrokes, suggestMeaning } from './lineMeaning';
import { page, stroke } from './testSupport';
import type { VectorStroke } from './vectorTypes';

const box: Corners = [
  [0, 0],
  [400, 0],
  [400, 400],
  [0, 400],
];
const frame = page([], 500, 500);

/** Eight creases of one style spread across a 400 square, none on the outline. */
const creases = (extra: Partial<VectorStroke>): VectorStroke[] =>
  Array.from({ length: 8 }, (_, i) => stroke([40 + i * 40, 30], [60 + i * 40, 370], extra));

const outline = (extra: Partial<VectorStroke> = {}): VectorStroke[] => [
  stroke([0, 0], [400, 0], extra),
  stroke([400, 0], [400, 400], extra),
  stroke([400, 400], [0, 400], extra),
  stroke([0, 400], [0, 0], extra),
];

function suggestions(strokes: VectorStroke[]) {
  const groups = groupStrokes(strokes, { corners: box, page: frame });
  return groups.map((g) => ({ group: g, suggestion: suggestMeaning(g, groups) }));
}

describe('dashClassOf', () => {
  it.each([
    [[], 1, 'solid'],
    [[1, 2], 1, 'dotted'],
    [[6, 3], 1, 'dashed'],
    [[8, 2, 1, 2], 1, 'dash-dot'],
    [[4, 2, 4, 2], 1, 'dashed'],
    [[8, 2, 1, 2, 1, 2], 1, 'dash-dot-dot'],
    [[0.3, 2], 0.25, 'dotted'],
    [[2, 2], 1, 'dashed'],
  ] as const)('%j at width %d is %s', (dash, width, expected) => {
    expect(dashClassOf(dash, width)).toBe(expected);
  });
});

describe('groupStrokes', () => {
  it('groups by colour, dash class and width, and keeps near colours and widths together', () => {
    const strokes = [
      stroke([0, 0], [10, 0], { color: '#ff0000', width: 1 }),
      stroke([0, 1], [10, 1], { color: '#fa0505', width: 1.1 }),
      stroke([0, 2], [10, 2], { color: '#ff0000', width: 3 }),
      stroke([0, 3], [10, 3], { color: '#ff0000', width: 1, dash: [6, 3] }),
      stroke([0, 4], [10, 4], { color: '#0000ff', width: 1 }),
      stroke([0, 5], [10, 5], { color: null, width: 1 }),
    ];
    const groups = groupStrokes(strokes);
    expect(groups.map((g) => g.strokes.length)).toEqual([2, 1, 1, 1, 1]);
    expect(groups[0]).toMatchObject({ dashClass: 'solid', length: 20, outlineLength: 0 });
    expect(groups[3].color).toBe('#0000ff');
    expect(groups[4].color).toBeNull();
    expect(new Set(groups.map((g) => g.id)).size).toBe(5);
  });

  it('measures how much of a group runs along the outline', () => {
    const groups = groupStrokes([...outline(), ...creases({})], { corners: box, page: frame });
    expect(groups).toHaveLength(1);
    expect(groups[0].outlineLength).toBe(1600);
    const apart = groupStrokes([...outline({ width: 3 }), ...creases({})], {
      corners: box,
      page: frame,
    });
    expect(apart.map((g) => g.outlineLength)).toEqual([1600, 0]);
  });
});

describe('suggestMeaning', () => {
  it('reads red as mountain, blue as valley and the outline as the border', () => {
    const result = suggestions([
      ...outline({ width: 2 }),
      ...creases({ color: '#e00000' }),
      ...creases({ color: '#0000e0' }).map((s) => ({ ...s, a: [s.a[0], 60] as [number, number] })),
    ]);
    expect(result.map((r) => r.suggestion.meaning)).toEqual(['border', 'mountain', 'valley']);
    expect(result.every((r) => !r.suggestion.mountainValleyAmbiguous)).toBe(true);
    expect(result[0].suggestion.reason).toBe('outline');
    expect(result[1].suggestion.reason).toBe('colour');
  });

  it('reads dash-dot as mountain and dashed as valley when the colours say nothing', () => {
    const result = suggestions([
      ...outline({ width: 2 }),
      ...creases({ dash: [8, 2, 1, 2] }),
      ...creases({ dash: [6, 3] }).map((s) => ({ ...s, a: [s.a[0], 60] as [number, number] })),
    ]);
    expect(result.map((r) => [r.suggestion.meaning, r.suggestion.reason])).toEqual([
      ['border', 'outline'],
      ['mountain', 'dash'],
      ['valley', 'dash'],
    ]);
  });

  it('takes colour over dash', () => {
    const [{ suggestion }] = suggestions(creases({ color: '#e00000', dash: [6, 3] }));
    expect(suggestion.meaning).toBe('mountain');
  });

  it('reads other saturated colours, dots and mid or light greys as auxiliary, and white as ignore', () => {
    const meaning = (extra: Partial<VectorStroke>) =>
      suggestions(creases(extra))[0].suggestion.meaning;
    expect(meaning({ color: '#00a000' })).toBe('auxiliary');
    expect(meaning({ color: '#ff00ff' })).toBe('auxiliary');
    expect(meaning({ color: '#000000', dash: [1, 2] })).toBe('auxiliary');
    expect(meaning({ color: '#b0b0b0' })).toBe('auxiliary');
    expect(meaning({ color: '#808080' })).toBe('auxiliary');
    expect(meaning({ color: '#303030' })).toBe('unassigned');
    expect(meaning({ color: '#ffffff' })).toBe('ignore');
  });

  it('cannot tell mountain from valley when every crease is one plain colour', () => {
    const result = suggestions([...outline({ width: 2 }), ...creases({})]);
    expect(result.map((r) => r.suggestion)).toEqual([
      { meaning: 'border', mountainValleyAmbiguous: false, reason: 'outline' },
      { meaning: 'unassigned', mountainValleyAmbiguous: true, reason: 'neutral-solid' },
    ]);
  });

  it('flags a lone mountain colour as ambiguous, because no valley is there to tell it from', () => {
    const [{ suggestion }] = suggestions(creases({ color: '#e00000' }));
    expect(suggestion).toMatchObject({ meaning: 'mountain', mountainValleyAmbiguous: true });
  });

  it('suggests nothing without a colour it can read', () => {
    expect(suggestions(creases({ color: null }))[0].suggestion.meaning).toBe('unassigned');
  });
});
