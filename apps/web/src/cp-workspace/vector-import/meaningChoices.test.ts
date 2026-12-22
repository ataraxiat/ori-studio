import { describe, expect, it } from 'vitest';
import {
  hasBorder,
  initialMeaning,
  labelStrokes,
  meaningsInForce,
  paperEdgeStrokes,
  unassignedGroups,
} from './meaningChoices';
import type { Corners } from './geometry';
import { groupStrokes, suggestMeaning } from './lineMeaning';
import { stroke } from './testSupport';

const corners: Corners = [
  [0, 0],
  [10, 0],
  [10, 10],
  [0, 10],
];

describe('meaning choices', () => {
  it('imports a lone mountain colour unassigned, because nothing tells it from a valley', () => {
    expect(
      initialMeaning({ meaning: 'mountain', mountainValleyAmbiguous: true, reason: 'colour' })
    ).toBe('unassigned');
    expect(
      initialMeaning({ meaning: 'mountain', mountainValleyAmbiguous: false, reason: 'colour' })
    ).toBe('mountain');
    expect(
      initialMeaning({ meaning: 'auxiliary', mountainValleyAmbiguous: true, reason: 'colour' })
    ).toBe('auxiliary');
  });

  it('takes the owner’s choice over the suggestion, and labels every stroke with its group’s', () => {
    const groups = groupStrokes([
      stroke([0, 0], [5, 5], { color: '#e00000' }),
      stroke([0, 5], [5, 0], { color: '#0000e0' }),
    ]);
    const suggestions = groups.map((g) => suggestMeaning(g, groups));
    const meanings = meaningsInForce(groups, suggestions, { [groups[0].id]: 'valley' });
    expect(Object.values(meanings)).toEqual(['valley', 'valley']);
    expect(labelStrokes(groups, meanings).map((s) => s.meaning)).toEqual(['valley', 'valley']);
  });

  it('draws the paper’s edge from the box and finds an unassigned group', () => {
    const edge = paperEdgeStrokes(corners);
    expect(edge).toHaveLength(4);
    expect(edge.every((s) => s.meaning === 'border')).toBe(true);
    expect(edge[3]).toMatchObject({ a: [0, 10], b: [0, 0] });
    const groups = groupStrokes([stroke([0, 0], [5, 5])]);
    expect(unassignedGroups(groups, { [groups[0].id]: 'unassigned' })).toHaveLength(1);
    expect(hasBorder({ a: 'mountain' })).toBe(false);
    expect(hasBorder({ a: 'border' })).toBe(true);
  });
});
