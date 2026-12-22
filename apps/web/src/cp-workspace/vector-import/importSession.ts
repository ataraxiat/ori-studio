/**
 * What the owner has decided about one page of one file, and what follows from
 * it. The decisions are small and separate (route, which outline, where the box
 * is, what each group of lines means, that they have looked), and each later one
 * is only valid for the earlier ones, so changing an earlier one clears the later:
 * a new box makes new groups and the meanings must be confirmed again.
 *
 * Pure, so the dialog's rules can be tested without the dialog.
 */
import { findCreasePatterns, strokesInBox, type CpCandidate } from './creasePatternFinder';
import { pageCorners, type Corners } from './geometry';
import {
  groupStrokes,
  suggestMeaning,
  type MeaningSuggestion,
  type StrokeGroup,
} from './lineMeaning';
import { meaningsInForce, type MeaningChoice } from './meaningChoices';
import { chooseRoute, type RouteChoice } from './route';
import type { CleanSegment } from './cleanUp';
import type { VectorPage, VectorStroke } from './vectorTypes';

export type ImportRoute = 'vector' | 'raster';

export interface ImportChoices {
  /** The owner's switch; null follows what {@link chooseRoute} suggests. */
  route: ImportRoute | null;
  /** Which of the page's outlines. */
  candidate: number;
  /** A box the owner dragged; null follows the outline. */
  box: Corners | null;
  /** Groups the owner has given a meaning, by group id. */
  meanings: Readonly<Record<string, MeaningChoice>>;
  /** The owner has said the meanings are right. */
  confirmed: boolean;
  /** The group lit up on the page. */
  highlight: string | null;
}

export const INITIAL_CHOICES: ImportChoices = {
  route: null,
  candidate: 0,
  box: null,
  meanings: {},
  confirmed: false,
  highlight: null,
};

export type ImportAction =
  | { type: 'reset' }
  | { type: 'switch-route'; route: ImportRoute }
  | { type: 'select-candidate'; index: number }
  | { type: 'set-box'; box: Corners }
  | { type: 'set-meaning'; group: string; meaning: MeaningChoice }
  | { type: 'confirm'; confirmed: boolean }
  | { type: 'highlight'; group: string | null };

export function reduceChoices(state: ImportChoices, action: ImportAction): ImportChoices {
  switch (action.type) {
    case 'reset':
      return INITIAL_CHOICES;
    case 'switch-route':
      return { ...state, route: action.route };
    case 'select-candidate':
      return { ...state, candidate: action.index, box: null, confirmed: false, highlight: null };
    case 'set-box':
      return { ...state, box: action.box, confirmed: false, highlight: null };
    case 'set-meaning':
      return {
        ...state,
        meanings: { ...state.meanings, [action.group]: action.meaning },
        confirmed: false,
      };
    case 'confirm':
      return { ...state, confirmed: action.confirmed };
    case 'highlight':
      return { ...state, highlight: action.group };
  }
}

export interface ImportView {
  candidates: CpCandidate[];
  /** The box in force. */
  box: Corners;
  /** What {@link chooseRoute} suggests for that box, and why. */
  suggested: RouteChoice;
  /** The route in force: the owner's, else the suggestion. */
  route: ImportRoute;
  strokes: VectorStroke[];
  groups: StrokeGroup[];
  suggestions: MeaningSuggestion[];
  /** The meaning of each group, by id. */
  meanings: Record<string, MeaningChoice>;
}

export function candidatesOf(page: VectorPage): CpCandidate[] {
  return findCreasePatterns(page);
}

export function deriveImport(
  page: VectorPage,
  candidates: readonly CpCandidate[],
  choices: ImportChoices
): ImportView {
  const index = Math.min(Math.max(choices.candidate, 0), candidates.length - 1);
  const box = choices.box ?? candidates[index]?.corners ?? pageCorners(page);
  const suggested = chooseRoute(page, box);
  const strokes = strokesInBox(page, box);
  const groups = groupStrokes(strokes, { corners: box, page });
  const suggestions = groups.map((g) => suggestMeaning(g, groups));
  return {
    candidates: [...candidates],
    box,
    suggested,
    route: choices.route ?? suggested.route,
    strokes,
    groups,
    suggestions,
    meanings: meaningsInForce(groups, suggestions, choices.meanings),
  };
}

/** Paper units, where the longer side is 1. */
const ZERO_EXTENT = 1e-9;

export type ImportBlock =
  'no-lines' | 'zero-extent' | 'confirm-meanings' | 'choose-snap' | 'raster-unavailable';

/**
 * Why Import cannot be pressed yet, or null when it can. The first reason wins,
 * in the order the owner would meet them on the screen.
 */
export function importBlock(input: {
  route: ImportRoute;
  rasterAvailable: boolean;
  groups: readonly StrokeGroup[];
  meanings: Readonly<Record<string, MeaningChoice>>;
  confirmed: boolean;
  snapAsked: boolean;
  snapAnswered: boolean;
  /** The cleaned segments Import would add, once clean-up has run. */
  segments: readonly CleanSegment[] | null;
}): ImportBlock | null {
  if (input.route === 'raster') return input.rasterAvailable ? null : 'raster-unavailable';
  const used = input.groups.some((g) => input.meanings[g.id] !== 'ignore');
  if (!used) return 'no-lines';
  if (input.segments && input.segments.length > 0 && hasZeroExtent(input.segments)) {
    return 'zero-extent';
  }
  if (!input.confirmed) return 'confirm-meanings';
  if (input.snapAsked && !input.snapAnswered) return 'choose-snap';
  return null;
}

/**
 * Lines that all lie on one horizontal or one vertical line describe no paper.
 * The kernel's FOLD import scales by the pattern's height, so a flat pattern
 * comes back with non-finite points (implementation-plans/oristudio-cp-zero-extent-import.issue.md).
 */
function hasZeroExtent(segments: readonly CleanSegment[]): boolean {
  const xs = segments.flatMap((s) => [s.a[0], s.b[0]]);
  const ys = segments.flatMap((s) => [s.a[1], s.b[1]]);
  const flat = (values: number[]) => Math.max(...values) - Math.min(...values) <= ZERO_EXTENT;
  return flat(xs) || flat(ys);
}
