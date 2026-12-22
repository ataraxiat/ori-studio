/**
 * Strokes with meanings in, a crease pattern a FOLD file can carry out (spec
 * 7.5). The box's corners are mapped to the paper, then in order:
 *
 * 1. endpoints within the tolerance of one another become one vertex;
 * 2. a vertex within the tolerance of another line is moved onto it and splits it;
 * 3. lines that cross are split where they cross;
 * 4. segments with the same two ends are merged, so duplicates and overlapping
 *    collinear pieces (which step 2 has cut at each other's ends) collapse;
 * 5. a vertex where only two same-meaning segments meet along one line is dropped.
 *
 * A point moves only in steps 1 and 2, never farther than the tolerance, and
 * each move is in the report. Exactness and snapping to the paper's grid are
 * not done here.
 */
import { applyMatrix, type Matrix } from './affine';
import { boxFrame, distance, distanceToSegment, type Corners } from './geometry';
import type { StrokeMeaning } from './lineMeaning';
import type { Point } from './vectorTypes';

export type CleanMeaning = 'mountain' | 'valley' | 'border' | 'auxiliary' | 'unassigned';

export interface MeaningStroke {
  a: Point;
  b: Point;
  meaning: StrokeMeaning | 'unassigned';
}

export interface CleanSegment {
  a: Point;
  b: Point;
  meaning: CleanMeaning;
}

export interface PointMove {
  step: 'join' | 'snap-to-line';
  from: Point;
  to: Point;
  distance: number;
}

export interface CleanUpReport {
  /** The distance, in paper units, within which points were joined. */
  tolerance: number;
  input: number;
  ignored: number;
  /** Segments that collapsed to a point when their ends were joined. */
  degenerate: number;
  endpointsJoined: number;
  endpointsSnappedToLines: number;
  /** Segments cut where a vertex lay on them. */
  tJunctionsSplit: number;
  crossingsSplit: number;
  duplicatesMerged: number;
  /** Vertices dropped from the middle of a straight run of one meaning. */
  collinearVertices: number;
  /** Duplicates that disagreed (a mountain on a valley); they are left unassigned. */
  conflicts: number;
  /** A vertex within the tolerance of a second line that it was not joined to. */
  nearMisses: number;
  output: number;
  largestMove: number;
  /** Every point that moved, with where it was and where it went. */
  moves: PointMove[];
}

export interface CleanUpResult {
  segments: CleanSegment[];
  /** The paper in paper units: its longer side is 1, and a square within 2% is exactly 1 by 1. */
  paper: { width: number; height: number };
  /** Page coordinates to paper coordinates (x right, y down, as the page). */
  pageToPaper: Matrix;
  report: CleanUpReport;
}

const DEFAULT_TOLERANCE = 0.003;
const SQUARE = 0.02;
const EXACT = 1e-9;

const RANK: Readonly<Record<CleanMeaning, number>> = {
  unassigned: 0,
  auxiliary: 1,
  mountain: 2,
  valley: 2,
  border: 3,
};

function merged(a: CleanMeaning, b: CleanMeaning): { meaning: CleanMeaning; conflict: boolean } {
  if (a === b) return { meaning: a, conflict: false };
  if (RANK[a] === RANK[b]) return { meaning: 'unassigned', conflict: true };
  return { meaning: RANK[a] > RANK[b] ? a : b, conflict: false };
}

class Cells {
  private readonly cells = new Map<number, number[]>();
  constructor(private readonly size: number) {}
  private key(x: number, y: number) {
    return x * 100003 + y;
  }
  addBox(id: number, x0: number, y0: number, x1: number, y1: number) {
    for (let x = Math.floor(x0 / this.size); x <= Math.floor(x1 / this.size); x++) {
      for (let y = Math.floor(y0 / this.size); y <= Math.floor(y1 / this.size); y++) {
        const k = this.key(x, y);
        const list = this.cells.get(k);
        if (list) list.push(id);
        else this.cells.set(k, [id]);
      }
    }
  }
  around(p: Point, r: number): Set<number> {
    const out = new Set<number>();
    for (let x = Math.floor((p[0] - r) / this.size); x <= Math.floor((p[0] + r) / this.size); x++) {
      for (
        let y = Math.floor((p[1] - r) / this.size);
        y <= Math.floor((p[1] + r) / this.size);
        y++
      ) {
        for (const id of this.cells.get(this.key(x, y)) ?? []) out.add(id);
      }
    }
    return out;
  }
  pairs(): [number, number][] {
    const seen = new Set<number>();
    const out: [number, number][] = [];
    for (const list of this.cells.values()) {
      for (let i = 0; i < list.length; i++) {
        for (let j = i + 1; j < list.length; j++) {
          const [p, q] = list[i] < list[j] ? [list[i], list[j]] : [list[j], list[i]];
          const k = p * 4194304 + q;
          if (!seen.has(k)) {
            seen.add(k);
            out.push([p, q]);
          }
        }
      }
    }
    return out;
  }
}

interface Seg {
  a: number;
  b: number;
  meaning: CleanMeaning;
}

/** Split each segment at the vertices listed for it, in order along it. */
function splitAt(verts: Point[], segs: readonly Seg[], cuts: ReadonlyMap<number, number[]>): Seg[] {
  const out: Seg[] = [];
  segs.forEach((seg, i) => {
    const at = cuts.get(i);
    if (!at || at.length === 0) {
      out.push(seg);
      return;
    }
    const [ax, ay] = verts[seg.a];
    const [bx, by] = verts[seg.b];
    const along = (v: number) => (verts[v][0] - ax) * (bx - ax) + (verts[v][1] - ay) * (by - ay);
    const chain = [
      seg.a,
      ...[...new Set(at)]
        .filter((v) => v !== seg.a && v !== seg.b)
        .sort((p, q) => along(p) - along(q)),
      seg.b,
    ];
    for (let k = 0; k + 1 < chain.length; k++) {
      if (chain[k] !== chain[k + 1])
        out.push({ a: chain[k], b: chain[k + 1], meaning: seg.meaning });
    }
  });
  return out;
}

/**
 * Clean strokes into a crease pattern on the paper the box describes.
 * `tolerance` is in paper units, where the paper's longer side is 1.
 */
export function cleanUp(
  strokes: readonly MeaningStroke[],
  corners: Corners,
  options: { tolerance?: number } = {}
): CleanUpResult {
  const tol = options.tolerance ?? DEFAULT_TOLERANCE;
  const frame = boxFrame(corners);
  const long = Math.max(frame.width, frame.height, 1e-12);
  const square = Math.abs(frame.width / Math.max(frame.height, 1e-12) - 1) <= SQUARE;
  const paper = square
    ? { width: 1, height: 1 }
    : { width: frame.width / long, height: frame.height / long };
  const origin = frame.toBox([0, 0]);
  const ex = frame.toBox([1, 0]);
  const ey = frame.toBox([0, 1]);
  const pageToPaper: Matrix = [
    (ex[0] - origin[0]) * paper.width,
    (ex[1] - origin[1]) * paper.height,
    (ey[0] - origin[0]) * paper.width,
    (ey[1] - origin[1]) * paper.height,
    origin[0] * paper.width,
    origin[1] * paper.height,
  ];

  const moves: PointMove[] = [];
  const report: CleanUpReport = {
    tolerance: tol,
    input: strokes.length,
    ignored: 0,
    degenerate: 0,
    endpointsJoined: 0,
    endpointsSnappedToLines: 0,
    tJunctionsSplit: 0,
    crossingsSplit: 0,
    duplicatesMerged: 0,
    collinearVertices: 0,
    conflicts: 0,
    nearMisses: 0,
    output: 0,
    largestMove: 0,
    moves,
  };
  const record = (step: PointMove['step'], from: Point, to: Point) => {
    const d = distance(from, to);
    if (d <= EXACT) return;
    moves.push({ step, from, to, distance: d });
    report.largestMove = Math.max(report.largestMove, d);
    if (step === 'join') report.endpointsJoined++;
    else report.endpointsSnappedToLines++;
  };

  // 1. Join endpoints.
  const rawVerts: Point[] = [];
  const raw: Seg[] = [];
  for (const s of strokes) {
    if (s.meaning === 'ignore') {
      report.ignored++;
      continue;
    }
    rawVerts.push(applyMatrix(pageToPaper, s.a), applyMatrix(pageToPaper, s.b));
    raw.push({ a: rawVerts.length - 2, b: rawVerts.length - 1, meaning: s.meaning });
  }
  const verts: Point[] = rawVerts.map((p) => [p[0], p[1]]);
  const anchorOf: number[] = [];
  const anchors = new Cells(Math.max(tol, 1e-6));
  rawVerts.forEach((p, v) => {
    const near = [...anchors.around(p, tol)].find((a) => distance(verts[a], p) <= tol);
    if (near === undefined) {
      anchorOf[v] = v;
      anchors.addBox(v, p[0], p[1], p[0], p[1]);
    } else {
      anchorOf[v] = near;
      record('join', p, verts[near]);
      verts[v] = verts[near];
    }
  });
  let segs: Seg[] = [];
  for (const s of raw) {
    const a = anchorOf[s.a];
    const b = anchorOf[s.b];
    if (a === b) report.degenerate++;
    else segs.push({ a, b, meaning: s.meaning });
  }

  // 2. Move a vertex that lies near a line onto it, and split the line there.
  const cell = Math.max(tol * 4, 1 / 64);
  const grid = new Cells(cell);
  segs.forEach((s, i) => {
    const [p, q] = [verts[s.a], verts[s.b]];
    grid.addBox(
      i,
      Math.min(p[0], q[0]) - tol,
      Math.min(p[1], q[1]) - tol,
      Math.max(p[0], q[0]) + tol,
      Math.max(p[1], q[1]) + tol
    );
  });
  const cuts = new Map<number, number[]>();
  const used = new Set(segs.flatMap((s) => [s.a, s.b]));
  for (const v of [...used].sort((p, q) => p - q)) {
    const hits = [...grid.around(verts[v], tol)]
      .filter((i) => segs[i].a !== v && segs[i].b !== v)
      .map((i) => {
        const [p, q] = [verts[segs[i].a], verts[segs[i].b]];
        return { i, d: distanceToSegment(verts[v], p, q), p, q };
      })
      .filter(
        ({ d, p, q }) => d <= tol && distance(verts[v], p) > tol && distance(verts[v], q) > tol
      )
      .sort((x, y) => x.d - y.d);
    hits.forEach(({ i, p, q }, k) => {
      const from = verts[v];
      if (k === 0) {
        const dx = q[0] - p[0];
        const dy = q[1] - p[1];
        const t = ((from[0] - p[0]) * dx + (from[1] - p[1]) * dy) / (dx * dx + dy * dy);
        const to: Point = [p[0] + t * dx, p[1] + t * dy];
        record('snap-to-line', from, to);
        verts[v] = to;
      }
      if (distanceToSegment(verts[v], p, q) <= EXACT) {
        cuts.set(i, [...(cuts.get(i) ?? []), v]);
        report.tJunctionsSplit++;
      } else {
        report.nearMisses++;
      }
    });
  }
  segs = splitAt(verts, segs, cuts);

  // 3. Split at crossings.
  const crossGrid = new Cells(cell);
  segs.forEach((s, i) => {
    const [p, q] = [verts[s.a], verts[s.b]];
    crossGrid.addBox(
      i,
      Math.min(p[0], q[0]),
      Math.min(p[1], q[1]),
      Math.max(p[0], q[0]),
      Math.max(p[1], q[1])
    );
  });
  const crossAt = new Map<string, number>();
  const crossCuts = new Map<number, number[]>();
  for (const [i, j] of crossGrid.pairs()) {
    const [p, q] = [verts[segs[i].a], verts[segs[i].b]];
    const [r, s] = [verts[segs[j].a], verts[segs[j].b]];
    const d1x = q[0] - p[0];
    const d1y = q[1] - p[1];
    const d2x = s[0] - r[0];
    const d2y = s[1] - r[1];
    const den = d1x * d2y - d1y * d2x;
    if (Math.abs(den) < 1e-15) continue;
    const t = ((r[0] - p[0]) * d2y - (r[1] - p[1]) * d2x) / den;
    const u = ((r[0] - p[0]) * d1y - (r[1] - p[1]) * d1x) / den;
    if (t <= EXACT || t >= 1 - EXACT || u <= EXACT || u >= 1 - EXACT) continue;
    const point: Point = [p[0] + t * d1x, p[1] + t * d1y];
    const key = `${Math.round(point[0] / EXACT)},${Math.round(point[1] / EXACT)}`;
    let v = crossAt.get(key);
    if (v === undefined) {
      v = verts.push(point) - 1;
      crossAt.set(key, v);
    }
    crossCuts.set(i, [...(crossCuts.get(i) ?? []), v]);
    crossCuts.set(j, [...(crossCuts.get(j) ?? []), v]);
  }
  report.crossingsSplit = crossAt.size;
  segs = splitAt(verts, segs, crossCuts);

  // 4. Merge segments with the same ends.
  const byEnds = new Map<string, Seg>();
  for (const s of segs) {
    const key = s.a < s.b ? `${s.a}-${s.b}` : `${s.b}-${s.a}`;
    const held = byEnds.get(key);
    if (!held) {
      byEnds.set(key, { ...s });
      continue;
    }
    report.duplicatesMerged++;
    const result = merged(held.meaning, s.meaning);
    held.meaning = result.meaning;
    if (result.conflict) report.conflicts++;
  }
  segs = [...byEnds.values()];

  // 5. Drop a vertex in the middle of a straight run of one meaning.
  const incident = new Map<number, number[]>();
  segs.forEach((s, i) => {
    for (const v of [s.a, s.b]) incident.set(v, [...(incident.get(v) ?? []), i]);
  });
  const dead = new Set<number>();
  for (const [v, list] of incident) {
    if (list.length !== 2) continue;
    const [x, y] = list.map((i) => segs[i]);
    if (dead.has(list[0]) || dead.has(list[1]) || x.meaning !== y.meaning) continue;
    const ends = [x.a === v ? x.b : x.a, y.a === v ? y.b : y.a];
    if (ends[0] === ends[1]) continue;
    if (distanceToSegment(verts[v], verts[ends[0]], verts[ends[1]]) > EXACT) continue;
    const [p, q] = ends.map((e) => verts[e]);
    const along = (verts[v][0] - p[0]) * (q[0] - p[0]) + (verts[v][1] - p[1]) * (q[1] - p[1]);
    if (along <= 0 || along >= (q[0] - p[0]) ** 2 + (q[1] - p[1]) ** 2) continue;
    segs[list[0]] = { a: ends[0], b: ends[1], meaning: x.meaning };
    dead.add(list[1]);
    for (const e of ends)
      incident.set(
        e,
        (incident.get(e) ?? []).map((i) => (i === list[1] ? list[0] : i))
      );
    report.collinearVertices++;
  }
  segs = segs.filter((_, i) => !dead.has(i));

  const segments = segs.map((s) => ({ a: verts[s.a], b: verts[s.b], meaning: s.meaning }));
  report.output = segments.length;
  return { segments, paper, pageToPaper, report };
}
