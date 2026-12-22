import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { cleanUp, type CleanMeaning, type CleanSegment, type CleanUpResult } from './cleanUp';
import { findCreasePatterns, strokesInBox, type CpCandidate } from './creasePatternFinder';
import { distance, distanceToSegment } from './geometry';
import {
  groupStrokes,
  suggestMeaning,
  type MeaningSuggestion,
  type StrokeGroup,
} from './lineMeaning';
import type { Point, VectorPage, VectorStroke } from './vectorTypes';

/** `import.meta.url` is not a file URL under jsdom, so paths come from the directory. */
const here = import.meta.dirname;

export function fixtureBytes(name: string): Uint8Array {
  return new Uint8Array(readFileSync(join(here, '__fixtures__', name)));
}

export function fixtureText(name: string): string {
  return readFileSync(join(here, '__fixtures__', name), 'utf8');
}

const ASSIGNMENT: Record<string, CleanMeaning> = { M: 'mountain', V: 'valley', B: 'border' };

/** The kabuto crease pattern the fixtures were drawn from, in the unit square. */
export function kabutoReference(): CleanSegment[] {
  const fold = JSON.parse(
    readFileSync(join(here, '../../../../../tests/fixtures/flat-folder/kabuto.fold'), 'utf8')
  ) as { vertices_coords: Point[]; edges_vertices: [number, number][]; edges_assignment: string[] };
  return fold.edges_vertices.map(([i, j], k) => ({
    a: fold.vertices_coords[i],
    b: fold.vertices_coords[j],
    meaning: ASSIGNMENT[fold.edges_assignment[k]],
  }));
}

/** A reference pattern with every point sent through `map`, for a page that shows it turned. */
export function mapReference(
  reference: readonly CleanSegment[],
  map: (p: Point) => Point
): CleanSegment[] {
  return reference.map((s) => ({ ...s, a: map(s.a), b: map(s.b) }));
}

export interface GeometryError {
  /** The worst distance from a vertex of one pattern to the nearest vertex of the other. */
  vertex: number;
  /** The worst distance from a segment's midpoint to a segment of the same meaning in the other. */
  edge: number;
  /** The worst difference in total length of one meaning. */
  length: number;
  max: number;
}

function vertices(segments: readonly CleanSegment[]): Point[] {
  const out: Point[] = [];
  for (const s of segments)
    for (const p of [s.a, s.b]) if (!out.some((q) => distance(p, q) < 1e-7)) out.push(p);
  return out;
}

function worstNearest(from: readonly Point[], to: readonly Point[]): number {
  return Math.max(...from.map((p) => Math.min(...to.map((q) => distance(p, q)))));
}

function worstMidpoint(from: readonly CleanSegment[], onto: readonly CleanSegment[]): number {
  return Math.max(
    ...from.map((s) => {
      const mid: Point = [(s.a[0] + s.b[0]) / 2, (s.a[1] + s.b[1]) / 2];
      return Math.min(
        ...onto.filter((o) => o.meaning === s.meaning).map((o) => distanceToSegment(mid, o.a, o.b)),
        Infinity
      );
    })
  );
}

/** How far `actual` is from `expected`, in the units of both. Infinity when a meaning is missing. */
export function geometryError(
  expected: readonly CleanSegment[],
  actual: readonly CleanSegment[]
): GeometryError {
  const vertex = Math.max(
    worstNearest(vertices(expected), vertices(actual)),
    worstNearest(vertices(actual), vertices(expected))
  );
  const edge = Math.max(worstMidpoint(expected, actual), worstMidpoint(actual, expected));
  const total = (segments: readonly CleanSegment[], meaning: CleanMeaning) =>
    segments.filter((s) => s.meaning === meaning).reduce((sum, s) => sum + distance(s.a, s.b), 0);
  const length = Math.max(
    ...(['mountain', 'valley', 'border', 'auxiliary', 'unassigned'] as const).map((m) =>
      Math.abs(total(expected, m) - total(actual, m))
    )
  );
  return { vertex, edge, length, max: Math.max(vertex, edge, length) };
}

export interface Imported {
  candidates: CpCandidate[];
  best: CpCandidate;
  inBox: VectorStroke[];
  groups: StrokeGroup[];
  suggestions: MeaningSuggestion[];
  cleaned: CleanUpResult;
}

/** What the owner gets from a page by accepting every suggestion: finder, meaning and clean-up in turn. */
export function importThrough(page: VectorPage): Imported {
  const candidates = findCreasePatterns(page);
  const best = candidates[0];
  const inBox = strokesInBox(page, best.corners);
  const groups = groupStrokes(inBox, { corners: best.corners, page });
  const suggestions = groups.map((g) => suggestMeaning(g, groups));
  const labelled = groups.flatMap((g, i) =>
    g.strokes.map((s) => ({ a: s.a, b: s.b, meaning: suggestions[i].meaning }))
  );
  return { candidates, best, inBox, groups, suggestions, cleaned: cleanUp(labelled, best.corners) };
}

export function stroke(a: Point, b: Point, extra: Partial<VectorStroke> = {}): VectorStroke {
  return { a, b, color: '#000000', width: 1, dash: [], order: 0, fromFill: false, ...extra };
}

export function page(strokes: VectorStroke[], width = 500, height = 500): VectorPage {
  return {
    width,
    height,
    strokes: strokes.map((s, order) => ({ ...s, order })),
    curves: 0,
    images: 0,
  };
}

/** A file the repo already carries for another purpose, read where it lives. */
export function repoFileBytes(path: string): Uint8Array {
  return new Uint8Array(readFileSync(join(here, '../../../../..', path)));
}
