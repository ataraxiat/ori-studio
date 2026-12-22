/**
 * What the lines of a drawing mean (spec 7.4). Strokes are grouped by colour,
 * dash and width, and each group gets a suggested meaning from the common
 * conventions. These are only suggestions: the owner always confirms them,
 * because conventions vary and a drawing with every mountain and valley swapped
 * folds flat just as well, so no check can catch that.
 */
import { boxFrame, boxMargin, strokeLength, type Corners } from './geometry';
import type { VectorPage, VectorStroke } from './vectorTypes';

export type DashClass = 'solid' | 'dotted' | 'dashed' | 'dash-dot' | 'dash-dot-dot';

export type StrokeMeaning = 'mountain' | 'valley' | 'border' | 'auxiliary' | 'ignore';

/** A meaning a suggestion may also give: a crease whose direction nothing in the drawing tells. */
export type SuggestedMeaning = StrokeMeaning | 'unassigned';

export interface StrokeGroup {
  /** Stable for the same drawing: colour, dash class and width bucket. */
  id: string;
  color: string | null;
  dashClass: DashClass;
  /** The mean width, page units. */
  width: number;
  strokes: VectorStroke[];
  /** Summed length of the strokes, page units. */
  length: number;
  /** The part of that length that runs along the box's outline, 0 when no box was given. */
  outlineLength: number;
}

export interface MeaningSuggestion {
  meaning: SuggestedMeaning;
  /**
   * True when the drawing gives no way to tell mountain from valley for this
   * group: the import then leaves its creases unassigned for the owner to set.
   */
  mountainValleyAmbiguous: boolean;
  /** A short machine-readable cause, for the UI to word and for tests. */
  reason: 'outline' | 'colour' | 'dash' | 'grey' | 'neutral-solid';
}

/** How far apart two colours may be (RGB distance, 0 to 441) and still be one group. */
const SAME_COLOR = 40;
const WIDTH_STEP = 1.5;
const HAIRLINE = 0.15;

export function dashClassOf(dash: readonly number[], width: number): DashClass {
  if (dash.length < 2) return 'solid';
  const on = dash.filter((_, i) => i % 2 === 0);
  if (on.length === 1) return on[0] <= 1.5 * Math.max(width, 0.25) ? 'dotted' : 'dashed';
  if (on.length === 2) return Math.min(...on) / Math.max(...on) < 0.6 ? 'dash-dot' : 'dashed';
  return 'dash-dot-dot';
}

function rgb(hex: string): [number, number, number] {
  return [1, 3, 5].map((i) => Number.parseInt(hex.slice(i, i + 2), 16)) as [number, number, number];
}

function colorDistance(a: string | null, b: string | null): number {
  if (a === null || b === null) return a === b ? 0 : Infinity;
  const [r1, g1, b1] = rgb(a);
  const [r2, g2, b2] = rgb(b);
  return Math.hypot(r1 - r2, g1 - g2, b1 - b2);
}

function widthBucket(width: number): number {
  return width < HAIRLINE ? -99 : Math.round(Math.log(width) / Math.log(WIDTH_STEP));
}

function onOutline(stroke: VectorStroke, corners: Corners, margin: number): boolean {
  const frame = boxFrame(corners);
  const ms = margin / Math.max(frame.width, 1e-9);
  const mt = margin / Math.max(frame.height, 1e-9);
  const [s0, t0] = frame.toBox(stroke.a);
  const [s1, t1] = frame.toBox(stroke.b);
  return (
    (Math.abs(s0) <= ms && Math.abs(s1) <= ms) ||
    (Math.abs(s0 - 1) <= ms && Math.abs(s1 - 1) <= ms) ||
    (Math.abs(t0) <= mt && Math.abs(t1) <= mt) ||
    (Math.abs(t0 - 1) <= mt && Math.abs(t1 - 1) <= mt)
  );
}

/**
 * Group strokes by colour, dash class and width. With the box's corners, each
 * group also records how much of it lies along the outline, which is how the
 * border group is found.
 */
export function groupStrokes(
  strokes: readonly VectorStroke[],
  box?: { corners: Corners; page: Pick<VectorPage, 'width' | 'height'> }
): StrokeGroup[] {
  const groups: StrokeGroup[] = [];
  const widths = new Map<StrokeGroup, number>();
  for (const stroke of strokes) {
    const dashClass = dashClassOf(stroke.dash, stroke.width);
    const bucket = widthBucket(stroke.width);
    let group = groups.find(
      (g) =>
        g.dashClass === dashClass &&
        widthBucket(g.strokes[0].width) === bucket &&
        colorDistance(g.color, stroke.color) <= SAME_COLOR
    );
    if (!group) {
      group = {
        id: `${stroke.color ?? 'unknown'}|${dashClass}|w${bucket}`,
        color: stroke.color,
        dashClass,
        width: 0,
        strokes: [],
        length: 0,
        outlineLength: 0,
      };
      groups.push(group);
      widths.set(group, 0);
    }
    const length = strokeLength(stroke);
    group.strokes.push(stroke);
    group.length += length;
    widths.set(group, (widths.get(group) ?? 0) + stroke.width);
    if (box && onOutline(stroke, box.corners, boxMargin(box.page))) group.outlineLength += length;
  }
  for (const group of groups) group.width = (widths.get(group) ?? 0) / group.strokes.length;
  return groups;
}

function hsl(hex: string): { h: number; s: number; l: number } {
  const [r, g, b] = rgb(hex).map((v) => v / 255);
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const l = (max + min) / 2;
  const d = max - min;
  if (d === 0) return { h: 0, s: 0, l };
  const s = d / (1 - Math.abs(2 * l - 1));
  const h = max === r ? ((g - b) / d + 6) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return { h: h * 60, s, l };
}

type Cue = 'mountain' | 'valley' | 'auxiliary' | 'ignore';

/** What a group's colour and dash say by themselves, or null when they say nothing. */
function cueOf(group: StrokeGroup): { cue: Cue; reason: 'colour' | 'dash' | 'grey' } | null {
  if (group.color !== null) {
    const { h, s, l } = hsl(group.color);
    if (s >= 0.35 && l >= 0.15 && l <= 0.85) {
      if (h <= 20 || h >= 340) return { cue: 'mountain', reason: 'colour' };
      if (h >= 190 && h <= 265) return { cue: 'valley', reason: 'colour' };
      return { cue: 'auxiliary', reason: 'colour' };
    }
    if (s < 0.35 && l >= 0.92) return { cue: 'ignore', reason: 'grey' };
    if (s < 0.35 && l >= 0.4) return { cue: 'auxiliary', reason: 'grey' };
  }
  if (group.dashClass === 'dash-dot' || group.dashClass === 'dash-dot-dot')
    return { cue: 'mountain', reason: 'dash' };
  if (group.dashClass === 'dashed') return { cue: 'valley', reason: 'dash' };
  if (group.dashClass === 'dotted') return { cue: 'auxiliary', reason: 'dash' };
  return null;
}

/** The suggestion for one group, given all of them so it can tell whether mountain and valley are both present. */
export function suggestMeaning(
  group: StrokeGroup,
  groups: readonly StrokeGroup[]
): MeaningSuggestion {
  if (group.length > 0 && group.outlineLength / group.length >= 0.5) {
    return { meaning: 'border', mountainValleyAmbiguous: false, reason: 'outline' };
  }
  const cued = cueOf(group);
  if (cued?.cue === 'ignore' || cued?.cue === 'auxiliary') {
    return { meaning: cued.cue, mountainValleyAmbiguous: false, reason: cued.reason };
  }
  const cues = groups.map((g) =>
    g.outlineLength / Math.max(g.length, 1e-9) >= 0.5 ? null : cueOf(g)?.cue
  );
  const bothKinds = cues.includes('mountain') && cues.includes('valley');
  if (cued) return { meaning: cued.cue, mountainValleyAmbiguous: !bothKinds, reason: cued.reason };
  return { meaning: 'unassigned', mountainValleyAmbiguous: true, reason: 'neutral-solid' };
}
