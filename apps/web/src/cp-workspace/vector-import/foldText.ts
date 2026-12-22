import type { CleanMeaning, CleanSegment } from './cleanUp';
import type { Point } from './vectorTypes';

const ASSIGNMENT: Readonly<Record<CleanMeaning, string>> = {
  mountain: 'M',
  valley: 'V',
  border: 'B',
  auxiliary: 'F',
  unassigned: 'U',
};

/**
 * The cleaned segments as FOLD text, for `importAddOristudioCpText` (format
 * `fold`). Auxiliary lines are FOLD's flat `F`, which the importer draws as an
 * auxiliary colour, and unassigned creases are `U`. Vertices that share
 * coordinates exactly are one vertex, which `cleanUp` guarantees for every
 * junction. Coordinates are the paper's, y down, as the page was.
 */
export function toFoldText(segments: readonly CleanSegment[]): string {
  const index = new Map<string, number>();
  const coords: Point[] = [];
  const vertex = (p: Point): number => {
    const key = `${p[0]},${p[1]}`;
    let i = index.get(key);
    if (i === undefined) {
      i = coords.push([p[0], p[1]]) - 1;
      index.set(key, i);
    }
    return i;
  };
  const edges = segments.map((s) => [vertex(s.a), vertex(s.b)]);
  return JSON.stringify({
    file_spec: 1.1,
    file_creator: 'Ori Studio vector import',
    frame_classes: ['creasePattern'],
    vertices_coords: coords,
    edges_vertices: edges,
    edges_assignment: segments.map((s) => ASSIGNMENT[s.meaning]),
  });
}
