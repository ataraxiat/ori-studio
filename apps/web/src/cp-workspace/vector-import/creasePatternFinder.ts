/**
 * Where on a page the crease pattern is (spec 7.3): square or rectangular
 * outlines, turned or not, drawn as one shape or as separate lines, ranked by
 * how many connected segments they enclose.
 *
 * Pieces that lie on one line and touch are merged into a maximal line first,
 * because an outline is often split at every crease that meets it. An outline
 * is then four maximal lines that meet in right angles at their own ends.
 */
import {
  boxFrame,
  boxMargin,
  distance,
  distanceToSegment,
  orderCorners,
  pageCorners,
  segmentDistance,
  strokeLength,
  strokesInBox,
  type Corners,
} from './geometry';
import type { Point, VectorPage, VectorStroke } from './vectorTypes';

export { strokesInBox } from './geometry';

export interface CpCandidate {
  corners: Corners;
  evidence: {
    /** `page` when no outline was found and the whole page stands in. */
    kind: 'outline' | 'page';
    /** Strokes inside the box that are not the outline itself. */
    enclosed: number;
    /** Those of them linked to the outline through touching strokes. */
    connected: number;
    /** Area of the box in page units. */
    area: number;
  };
}

/** Fewest strokes inside an outline for it to count as a crease pattern. */
const MIN_ENCLOSED = 3;
/** The shortest side an outline may have, as a share of the page diagonal. */
const MIN_SIDE = 0.03;
/** How far from square two lines may be and still make a corner (cosine of the angle). */
const RIGHT_ANGLE = 0.026;
const MAX_CANDIDATES = 40;

interface MaxLine {
  a: Point;
  b: Point;
  length: number;
  ux: number;
  uy: number;
  pieces: number[];
}

class Grid {
  private readonly cells = new Map<number, number[]>();
  constructor(
    private readonly cell: number,
    strokes: readonly VectorStroke[]
  ) {
    strokes.forEach((s, i) => {
      const x0 = Math.floor(Math.min(s.a[0], s.b[0]) / cell);
      const x1 = Math.floor(Math.max(s.a[0], s.b[0]) / cell);
      const y0 = Math.floor(Math.min(s.a[1], s.b[1]) / cell);
      const y1 = Math.floor(Math.max(s.a[1], s.b[1]) / cell);
      for (let x = x0; x <= x1; x++) {
        for (let y = y0; y <= y1; y++) {
          const key = x * 100003 + y;
          const list = this.cells.get(key);
          if (list) list.push(i);
          else this.cells.set(key, [i]);
        }
      }
    });
  }

  near(p: Point, radius: number): Set<number> {
    const out = new Set<number>();
    const c = this.cell;
    for (let x = Math.floor((p[0] - radius) / c); x <= Math.floor((p[0] + radius) / c); x++) {
      for (let y = Math.floor((p[1] - radius) / c); y <= Math.floor((p[1] + radius) / c); y++) {
        for (const i of this.cells.get(x * 100003 + y) ?? []) out.add(i);
      }
    }
    return out;
  }
}

function gridCell(page: VectorPage, tol: number): number {
  return Math.max(Math.hypot(page.width, page.height) / 64, tol * 4, 1e-6);
}

function find(parent: number[], i: number): number {
  while (parent[i] !== i) {
    parent[i] = parent[parent[i]];
    i = parent[i];
  }
  return i;
}

function maximalLines(strokes: readonly VectorStroke[], grid: Grid, tol: number): MaxLine[] {
  const parent = strokes.map((_, i) => i);
  strokes.forEach((s, i) => {
    for (const end of [s.a, s.b]) {
      for (const j of grid.near(end, tol)) {
        if (j === i || find(parent, i) === find(parent, j)) continue;
        const o = strokes[j];
        if (distanceToSegment(end, o.a, o.b) > tol) continue;
        const [short, long] = strokeLength(s) <= strokeLength(o) ? [s, o] : [o, s];
        if (distanceToLine(short.a, long) <= tol && distanceToLine(short.b, long) <= tol) {
          parent[find(parent, i)] = find(parent, j);
        }
      }
    }
  });
  const groups = new Map<number, number[]>();
  strokes.forEach((_, i) => {
    const root = find(parent, i);
    const list = groups.get(root);
    if (list) list.push(i);
    else groups.set(root, [i]);
  });
  const lines: MaxLine[] = [];
  for (const pieces of groups.values()) {
    const longest = pieces.reduce((best, i) =>
      strokeLength(strokes[i]) > strokeLength(strokes[best]) ? i : best
    );
    const ref = strokes[longest];
    const len = strokeLength(ref);
    const ux = (ref.b[0] - ref.a[0]) / len;
    const uy = (ref.b[1] - ref.a[1]) / len;
    let lo: Point = ref.a;
    let hi: Point = ref.b;
    let loT = Infinity;
    let hiT = -Infinity;
    for (const i of pieces) {
      for (const p of [strokes[i].a, strokes[i].b]) {
        const t = (p[0] - ref.a[0]) * ux + (p[1] - ref.a[1]) * uy;
        if (t < loT) [loT, lo] = [t, p];
        if (t > hiT) [hiT, hi] = [t, p];
      }
    }
    const span = distance(lo, hi) || 1;
    lines.push({
      a: lo,
      b: hi,
      length: hiT - loT,
      ux: (hi[0] - lo[0]) / span,
      uy: (hi[1] - lo[1]) / span,
      pieces,
    });
  }
  return lines;
}

function distanceToLine(p: Point, s: { a: Point; b: Point }): number {
  const len = strokeLength(s);
  if (len === 0) return distance(p, s.a);
  return Math.abs((p[0] - s.a[0]) * (s.b[1] - s.a[1]) - (p[1] - s.a[1]) * (s.b[0] - s.a[0])) / len;
}

interface Corner {
  other: number;
  point: Point;
  /** Which end of this line the corner is at: 0 for `a`, 1 for `b`. */
  endHere: 0 | 1;
  endThere: 0 | 1;
}

function cornersOf(lines: readonly MaxLine[], tol: number): Corner[][] {
  const out: Corner[][] = lines.map(() => []);
  for (let i = 0; i < lines.length; i++) {
    for (let j = i + 1; j < lines.length; j++) {
      const p = lines[i];
      const q = lines[j];
      if (Math.abs(p.ux * q.ux + p.uy * q.uy) > RIGHT_ANGLE) continue;
      const det = p.ux * q.uy - p.uy * q.ux;
      const t = ((q.a[0] - p.a[0]) * q.uy - (q.a[1] - p.a[1]) * q.ux) / det;
      const point: Point = [p.a[0] + t * p.ux, p.a[1] + t * p.uy];
      const reach = Math.max(tol * 2, 0.01 * Math.min(p.length, q.length));
      const endP = distance(point, p.a) <= distance(point, p.b) ? 0 : 1;
      const endQ = distance(point, q.a) <= distance(point, q.b) ? 0 : 1;
      if (distance(point, endP === 0 ? p.a : p.b) > reach) continue;
      if (distance(point, endQ === 0 ? q.a : q.b) > reach) continue;
      out[i].push({ other: j, point, endHere: endP, endThere: endQ });
      out[j].push({ other: i, point, endHere: endQ, endThere: endP });
    }
  }
  return out;
}

function rectangles(
  lines: readonly MaxLine[],
  corners: Corner[][]
): { sides: number[]; points: Point[] }[] {
  const found = new Map<string, { sides: number[]; points: Point[] }>();
  for (let a = 0; a < lines.length; a++) {
    for (const ab of corners[a]) {
      for (const ad of corners[a]) {
        if (ab.endHere === ad.endHere || ab.other === ad.other) continue;
        const b = ab.other;
        const d = ad.other;
        for (const bc of corners[b]) {
          if (bc.endHere === ab.endThere || bc.other === a || bc.other === d) continue;
          const c = bc.other;
          const dc = corners[d].find(
            (k) => k.other === c && k.endHere !== ad.endThere && k.endThere !== bc.endThere
          );
          if (!dc) continue;
          const sides = [a, b, c, d];
          const key = [...sides].sort((x, y) => x - y).join(',');
          if (!found.has(key))
            found.set(key, { sides, points: [ab.point, bc.point, dc.point, ad.point] });
        }
      }
    }
  }
  return [...found.values()];
}

/**
 * The size of the largest network of touching strokes inside the box, not
 * counting the outline's own: how much of what is enclosed hangs together.
 * Strokes touch when they cross or come within the tolerance of each other.
 */
function connectedCount(
  inside: readonly VectorStroke[],
  outline: ReadonlySet<VectorStroke>,
  tol: number,
  cell: number
): number {
  const grid = new Grid(cell, inside);
  const parent = inside.map((_, i) => i);
  inside.forEach((s, i) => {
    const mid: Point = [(s.a[0] + s.b[0]) / 2, (s.a[1] + s.b[1]) / 2];
    for (const j of grid.near(mid, strokeLength(s) / 2 + tol)) {
      if (j <= i || find(parent, i) === find(parent, j)) continue;
      if (segmentDistance(s.a, s.b, inside[j].a, inside[j].b) <= tol)
        parent[find(parent, i)] = find(parent, j);
    }
  });
  const sizes = new Map<number, number>();
  inside.forEach((s, i) => {
    if (!outline.has(s)) sizes.set(find(parent, i), (sizes.get(find(parent, i)) ?? 0) + 1);
  });
  let largest = 0;
  for (const size of sizes.values()) largest = Math.max(largest, size);
  return largest;
}

/** Crease pattern outlines on the page, best first; the whole page when there is none. */
export function findCreasePatterns(page: VectorPage): CpCandidate[] {
  const diag = Math.hypot(page.width, page.height);
  const tol = Math.max(0.05, 0.002 * diag);
  const strokes = page.strokes.filter((s) => strokeLength(s) > tol);
  const fallback: CpCandidate[] = [
    {
      corners: pageCorners(page),
      evidence: {
        kind: 'page',
        enclosed: strokes.length,
        connected: strokes.length,
        area: page.width * page.height,
      },
    },
  ];
  if (strokes.length < MIN_ENCLOSED + 4) return fallback;

  const cell = gridCell(page, tol);
  const grid = new Grid(cell, strokes);
  const lines = maximalLines(strokes, grid, tol).filter((l) => l.length >= MIN_SIDE * diag);
  const found: CpCandidate[] = [];
  for (const rect of rectangles(lines, cornersOf(lines, tol))) {
    const corners = orderCorners(rect.points);
    const frame = boxFrame(corners);
    if (Math.min(frame.width, frame.height) < MIN_SIDE * diag) continue;
    const outline = new Set(rect.sides.flatMap((i) => lines[i].pieces.map((p) => strokes[p])));
    const inside = strokesInBox({ ...page, strokes }, corners, Math.max(tol, boxMargin(page)));
    const enclosed = inside.filter((s) => !outline.has(s)).length;
    if (enclosed < MIN_ENCLOSED) continue;
    found.push({
      corners,
      evidence: {
        kind: 'outline',
        enclosed,
        connected: connectedCount(inside, outline, tol, cell),
        area: frame.width * frame.height,
      },
    });
  }
  const ranked = found
    .sort(
      (p, q) => q.evidence.connected - p.evidence.connected || q.evidence.area - p.evidence.area
    )
    .reduce<CpCandidate[]>((kept, c) => {
      const twin = kept.some((k) =>
        k.corners.every((p, i) => distance(p, c.corners[i]) <= 2 * tol)
      );
      return twin ? kept : [...kept, c];
    }, [])
    .slice(0, MAX_CANDIDATES);
  return ranked.length > 0 ? ranked : fallback;
}
