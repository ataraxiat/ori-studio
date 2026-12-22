import type { MeaningStroke } from './cleanUp';
import type {
  StrokeGroup,
  MeaningSuggestion,
  StrokeMeaning,
  SuggestedMeaning,
} from './lineMeaning';
import type { Corners } from './geometry';
import type { Point } from './vectorTypes';

/** What the owner can make a group of lines mean. */
export const MEANING_CHOICES = [
  'mountain',
  'valley',
  'border',
  'auxiliary',
  'unassigned',
  'ignore',
] as const satisfies readonly SuggestedMeaning[];

export type MeaningChoice = (typeof MEANING_CHOICES)[number];

/**
 * The meaning a group starts on. A mountain or valley colour with nothing of the
 * other kind to tell it from is a guess about direction, so the import leaves
 * those creases unassigned (spec 7.4) and the owner can still choose a direction.
 */
export function initialMeaning(suggestion: MeaningSuggestion): MeaningChoice {
  if (
    suggestion.mountainValleyAmbiguous &&
    (suggestion.meaning === 'mountain' || suggestion.meaning === 'valley')
  ) {
    return 'unassigned';
  }
  return suggestion.meaning;
}

/** The meanings in force: the owner's choice for a group, else where it started. */
export function meaningsInForce(
  groups: readonly StrokeGroup[],
  suggestions: readonly MeaningSuggestion[],
  chosen: Readonly<Record<string, MeaningChoice>>
): Record<string, MeaningChoice> {
  return Object.fromEntries(
    groups.map((group, i) => [group.id, chosen[group.id] ?? initialMeaning(suggestions[i])])
  );
}

/** Every stroke of every group, labelled with its group's meaning. */
export function labelStrokes(
  groups: readonly StrokeGroup[],
  meanings: Readonly<Record<string, MeaningChoice>>
): MeaningStroke[] {
  return groups.flatMap((group) =>
    group.strokes.map((s) => ({
      a: s.a,
      b: s.b,
      meaning: meanings[group.id] as StrokeMeaning | 'unassigned',
    }))
  );
}

/**
 * The paper's edge as four strokes along the box, for a drawing whose own border
 * was not chosen: the pattern still needs a paper to be imported onto, and the
 * clean-up then splits the edge where creases meet it.
 */
export function paperEdgeStrokes(corners: Corners): MeaningStroke[] {
  return corners.map((a, i) => ({
    a: a as Point,
    b: corners[(i + 1) % 4] as Point,
    meaning: 'border',
  }));
}

/** True when some group the owner called a border exists, among groups that are not ignored. */
export function hasBorder(meanings: Readonly<Record<string, MeaningChoice>>): boolean {
  return Object.values(meanings).includes('border');
}

/** The groups that import their creases unassigned. */
export function unassignedGroups(
  groups: readonly StrokeGroup[],
  meanings: Readonly<Record<string, MeaningChoice>>
): StrokeGroup[] {
  return groups.filter((g) => meanings[g.id] === 'unassigned');
}
