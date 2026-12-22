/**
 * The exactness check on a cleaned import (spec 7.5), and the snap it may offer.
 *
 * The check is the precrease crate's own (`exactness.rs`), reached through its
 * wasm worker the way References reaches it: the sheet is given by its outline,
 * and the answer says whether every line sits on a lattice of folds a person
 * can make (exact), would after a small move (snappable), or does not
 * (off-lattice). The crate says which lines go where; it does not hand back the
 * moved points, so they are read here from the snapped lines: a corner goes to
 * where the snapped lines through it cross, and a point on one line goes to its
 * foot on it.
 *
 * Nothing here moves what the owner sees. A snap is returned as a second set of
 * segments with the largest movement named, and applied only when asked for.
 */
import {
  getPrecreaseClient,
  releasePrecreaseClient,
  retainPrecreaseClient,
  whilePrecreaseClientAlive,
} from '../../store/workspaceStore/precreaseRuntime';
import type { PrecreaseComponent, PrecreaseLine } from '../references/sheetFrames';
import { applyPrecreaseAffine } from '../references/sheetFrames';
import type { CleanMeaning, CleanSegment } from './cleanUp';
import type { Point } from './vectorTypes';

export type ExactnessVerdict =
  | { kind: 'exact' }
  | {
      kind: 'snappable';
      /** The segments with every moved point where the snap puts it. */
      segments: CleanSegment[];
      /** The farthest any point moves, in paper units (the longer side is 1). */
      largestMove: number;
    }
  | { kind: 'off-lattice'; lines: number }
  | { kind: 'unchecked' };

/** Oriedita colour codes, which is what the planner reads (`LineKind::from_color`). */
const COLOR_CODE: Readonly<Record<CleanMeaning, number>> = {
  border: 0,
  mountain: 1,
  valley: 2,
  auxiliary: 3,
  unassigned: -1,
};

/** The part of the planner's `SnappedComponent` this reads. */
interface SnappedShape {
  lines: { line: PrecreaseLine; segment_indices: number[] }[];
}

type AnalysedComponent = PrecreaseComponent & { exactness: { snapped?: SnappedShape } | null };

const PARALLEL = 1e-9;

function normalised(line: PrecreaseLine): { n: Point; d: number } {
  const length = Math.hypot(line.n[0], line.n[1]) || 1;
  return { n: [line.n[0] / length, line.n[1] / length], d: line.d / length };
}

function keyOf(p: Point): string {
  return `${p[0]},${p[1]}`;
}

/**
 * `segments` with each vertex moved to the lattice, read from the analysis of
 * those same segments (index for index). Null when the analysis has no snap or no
 * frame to read it in.
 */
export function snapSegments(
  segments: readonly CleanSegment[],
  component: PrecreaseComponent
): { segments: CleanSegment[]; largestMove: number } | null {
  const { affines } = component;
  const snapped = (component as AnalysedComponent).exactness?.snapped;
  if (!affines || !snapped) return null;

  const lineOfSegment = new Map<number, { n: Point; d: number }>();
  for (const entry of snapped.lines) {
    const line = normalised(entry.line);
    for (const index of entry.segment_indices) lineOfSegment.set(index, line);
  }

  const touching = new Map<string, { at: Point; lines: { n: Point; d: number }[] }>();
  segments.forEach((segment, index) => {
    const line = lineOfSegment.get(index);
    for (const p of [segment.a, segment.b]) {
      const entry = touching.get(keyOf(p)) ?? { at: p, lines: [] };
      if (line) entry.lines.push(line);
      touching.set(keyOf(p), entry);
    }
  });

  const moved = new Map<string, Point>();
  let largestMove = 0;
  for (const [key, { at, lines }] of touching) {
    const unit = applyPrecreaseAffine(affines.model_to_unit, { x: at[0], y: at[1] });
    let target: Point = [unit.x, unit.y];
    const first = lines[0];
    if (first) {
      const second = lines.find(
        (l) => Math.abs(first.n[0] * l.n[1] - first.n[1] * l.n[0]) > PARALLEL
      );
      if (second) {
        const det = first.n[0] * second.n[1] - first.n[1] * second.n[0];
        target = [
          (first.d * second.n[1] - first.n[1] * second.d) / det,
          (first.n[0] * second.d - first.d * second.n[0]) / det,
        ];
      } else {
        const off = first.n[0] * unit.x + first.n[1] * unit.y - first.d;
        target = [unit.x - off * first.n[0], unit.y - off * first.n[1]];
      }
    }
    const model = applyPrecreaseAffine(affines.unit_to_model, { x: target[0], y: target[1] });
    const to: Point = [model.x, model.y];
    largestMove = Math.max(largestMove, Math.hypot(to[0] - at[0], to[1] - at[1]));
    moved.set(key, to);
  }

  const seen = new Set<string>();
  const out: CleanSegment[] = [];
  for (const segment of segments) {
    const a = moved.get(keyOf(segment.a)) ?? segment.a;
    const b = moved.get(keyOf(segment.b)) ?? segment.b;
    if (keyOf(a) === keyOf(b)) continue;
    const id = keyOf(a) < keyOf(b) ? `${keyOf(a)}|${keyOf(b)}` : `${keyOf(b)}|${keyOf(a)}`;
    if (seen.has(id)) continue;
    seen.add(id);
    out.push({ ...segment, a, b });
  }
  return { segments: out, largestMove };
}

/** The verdict for an analysed sheet, with the snap worked out when it has one. */
export function verdictOf(
  segments: readonly CleanSegment[],
  component: PrecreaseComponent | undefined
): ExactnessVerdict {
  const exactness = component?.exactness;
  if (!component || !exactness) return { kind: 'unchecked' };
  if (exactness.class === 'exact') return { kind: 'exact' };
  if (exactness.class === 'off_lattice') {
    return { kind: 'off-lattice', lines: exactness.off_lattice_lines };
  }
  const snap = snapSegments(segments, component);
  if (!snap) return { kind: 'unchecked' };
  if (snap.largestMove <= 1e-9) return { kind: 'exact' };
  return { kind: 'snappable', segments: snap.segments, largestMove: snap.largestMove };
}

/** Run the check on cleaned segments, on the paper they were cleaned onto. */
export async function checkExactness(
  segments: readonly CleanSegment[],
  paper: { width: number; height: number }
): Promise<ExactnessVerdict> {
  if (segments.length === 0) return { kind: 'unchecked' };
  retainPrecreaseClient();
  try {
    const flat = new Float64Array(segments.length * 4);
    segments.forEach((s, i) => flat.set([s.a[0], s.a[1], s.b[0], s.b[1]], i * 4));
    const outline = Float64Array.of(
      0,
      0,
      paper.width,
      0,
      paper.width,
      paper.height,
      0,
      paper.height
    );
    const analysis = await whilePrecreaseClientAlive(
      getPrecreaseClient().sheetComponent(
        0,
        outline,
        flat,
        Int32Array.from(segments, (s) => COLOR_CODE[s.meaning]),
        Uint32Array.from(segments, (_, i) => i)
      )
    );
    return verdictOf(segments, analysis.components[0]);
  } catch {
    return { kind: 'unchecked' };
  } finally {
    releasePrecreaseClient();
  }
}
