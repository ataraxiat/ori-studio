import { describe, expect, it } from 'vitest';
import { cleanUp, type CleanSegment, type MeaningStroke } from './cleanUp';
import type { Corners } from './geometry';
import { toFoldText } from './foldText';
import { geometryError, kabutoReference } from './testSupport';
import type { Point } from './vectorTypes';

const unit: Corners = [
  [0, 0],
  [1, 0],
  [1, 1],
  [0, 1],
];
const seg = (
  a: Point,
  b: Point,
  meaning: MeaningStroke['meaning'] = 'mountain'
): MeaningStroke => ({ a, b, meaning });
const listed = (segments: readonly CleanSegment[]) =>
  segments
    .map((s) => `${s.meaning}:${[...s.a, ...s.b].map((n) => Math.round(n * 1e6) / 1e6).join(',')}`)
    .sort();

describe('the paper', () => {
  it('maps a square box onto the unit square', () => {
    const { paper, pageToPaper } = cleanUp(
      [],
      [
        [100, 50],
        [300, 50],
        [300, 250],
        [100, 250],
      ]
    );
    expect(paper).toEqual({ width: 1, height: 1 });
    expect(pageToPaper.map((n) => Math.round(n * 1e9) / 1e9)).toEqual([
      0.005, 0, 0, 0.005, -0.5, -0.25,
    ]);
  });

  it('keeps the aspect of a box that is not square, longer side 1, and snaps one within 2% to square', () => {
    expect(
      cleanUp(
        [],
        [
          [0, 0],
          [400, 0],
          [400, 200],
          [0, 200],
        ]
      ).paper
    ).toEqual({ width: 1, height: 0.5 });
    expect(
      cleanUp(
        [],
        [
          [0, 0],
          [200, 0],
          [200, 400],
          [0, 400],
        ]
      ).paper
    ).toEqual({ width: 0.5, height: 1 });
    expect(
      cleanUp(
        [],
        [
          [0, 0],
          [400, 0],
          [400, 394],
          [0, 394],
        ]
      ).paper
    ).toEqual({ width: 1, height: 1 });
    expect(
      cleanUp(
        [],
        [
          [0, 0],
          [400, 0],
          [400, 380],
          [0, 380],
        ]
      ).paper.height
    ).toBeCloseTo(0.95);
  });

  it('turns a tilted box upright', () => {
    const c = Math.cos(Math.PI / 6);
    const s = Math.sin(Math.PI / 6);
    const corners: Corners = [
      [100, 100],
      [100 + 200 * c, 100 + 200 * s],
      [100 + 200 * c - 200 * s, 100 + 200 * s + 200 * c],
      [100 - 200 * s, 100 + 200 * c],
    ];
    const result = cleanUp(
      [seg(corners[0], corners[1], 'border'), seg(corners[1], corners[2], 'border')],
      corners
    );
    expect(listed(result.segments)).toEqual(['border:0,0,1,0', 'border:1,0,1,1']);
  });
});

describe('the kabuto, through every step', () => {
  const reference = kabutoReference();

  it('comes back as it went in, with nothing moved', () => {
    const result = cleanUp(
      reference.map((s) => seg(s.a, s.b, s.meaning)),
      unit
    );
    expect(geometryError(reference, result.segments).max).toBeLessThan(1e-9);
    expect(result.report).toMatchObject({
      moves: [],
      largestMove: 0,
      endpointsJoined: 0,
      endpointsSnappedToLines: 0,
      crossingsSplit: 0,
      duplicatesMerged: 0,
      conflicts: 0,
      degenerate: 0,
      ignored: 0,
    });
    expect(result.segments.length + result.report.collinearVertices).toBe(reference.length);
  });

  it('comes back from a page where it is scaled, turned and offset', () => {
    const angle = 0.4;
    const place = (p: Point): Point => [
      700 + 300 * (p[0] * Math.cos(angle) - p[1] * Math.sin(angle)),
      100 + 300 * (p[0] * Math.sin(angle) + p[1] * Math.cos(angle)),
    ];
    const corners = (
      [
        [0, 0],
        [1, 0],
        [1, 1],
        [0, 1],
      ] as Point[]
    ).map(place) as unknown as Corners;
    const result = cleanUp(
      reference.map((s) => seg(place(s.a), place(s.b), s.meaning)),
      corners
    );
    expect(geometryError(reference, result.segments).max).toBeLessThan(1e-9);
  });

  it('heals a drawing whose ends miss, overshoot and wander, and reports every move', () => {
    const wobble = (n: number): Point => [
      Math.sin(n * 12.9898) * 0.0012,
      Math.cos(n * 78.233) * 0.0012,
    ];
    const strokes = reference.map((s, i) =>
      seg(
        [s.a[0] + wobble(2 * i)[0], s.a[1] + wobble(2 * i)[1]],
        [s.b[0] + wobble(2 * i + 1)[0], s.b[1] + wobble(2 * i + 1)[1]],
        s.meaning
      )
    );
    const result = cleanUp(strokes, unit, { tolerance: 0.004 });
    const { report } = result;
    const error = geometryError(reference, result.segments);
    expect(Math.max(error.vertex, error.edge)).toBeLessThan(0.004);
    expect(report.moves.length).toBe(report.endpointsJoined + report.endpointsSnappedToLines);
    expect(report.moves.length).toBeGreaterThan(10);
    expect(report.largestMove).toBeGreaterThan(0);
    expect(report.largestMove).toBeLessThanOrEqual(0.004);
    expect(Math.max(...report.moves.map((m) => m.distance))).toBe(report.largestMove);
    for (const move of report.moves)
      expect(Math.hypot(move.to[0] - move.from[0], move.to[1] - move.from[1])).toBeCloseTo(
        move.distance,
        12
      );
    expect(result.segments).toHaveLength(reference.length);
  });

  it('writes a FOLD file with one vertex per junction and one assignment per edge', () => {
    const result = cleanUp(
      reference.map((s) => seg(s.a, s.b, s.meaning)),
      unit
    );
    const fold = JSON.parse(toFoldText(result.segments)) as {
      vertices_coords: Point[];
      edges_vertices: [number, number][];
      edges_assignment: string[];
      frame_classes: string[];
    };
    expect(fold.vertices_coords).toHaveLength(19 - result.report.collinearVertices);
    expect(fold.edges_vertices).toHaveLength(result.segments.length);
    expect(fold.frame_classes).toEqual(['creasePattern']);
    const letters = (meaning: string) => reference.filter((s) => s.meaning === meaning).length;
    expect(fold.edges_assignment.filter((a) => a === 'M')).toHaveLength(letters('mountain'));
    expect(fold.edges_assignment.filter((a) => a === 'V')).toHaveLength(letters('valley'));
    expect(fold.edges_assignment.filter((a) => a === 'B')).toHaveLength(letters('border'));
    const back = fold.edges_vertices.map(([i, j], k) => ({
      a: fold.vertices_coords[i],
      b: fold.vertices_coords[j],
      meaning: ({ M: 'mountain', V: 'valley', B: 'border' } as const)[
        fold.edges_assignment[k] as 'M'
      ],
    }));
    expect(geometryError(reference, back).max).toBeLessThan(1e-12);
  });
});

describe('each step', () => {
  it('joins endpoints within the tolerance and reports the move', () => {
    const result = cleanUp([seg([0, 0], [0.5, 0.5]), seg([0.5, 0.5003], [1, 0])], unit);
    expect(result.segments).toHaveLength(2);
    expect(result.segments[0].b).toEqual(result.segments[1].a);
    expect(result.report).toMatchObject({ endpointsJoined: 1 });
    expect(result.report.moves[0]).toMatchObject({ step: 'join', from: [0.5, 0.5003] });
    expect(result.report.largestMove).toBeCloseTo(0.0003, 9);
  });

  it('leaves points farther apart than the tolerance alone', () => {
    const result = cleanUp([seg([0, 0], [0.5, 0.5]), seg([0.5, 0.52], [1, 0])], unit);
    expect(result.report.moves).toEqual([]);
  });

  it('moves an end that stops short of a line onto it and splits the line there', () => {
    const result = cleanUp([seg([0, 0], [1, 0], 'border'), seg([0.5, 0.9], [0.5, 0.002])], unit);
    expect(listed(result.segments)).toEqual([
      'border:0,0,0.5,0',
      'border:0.5,0,1,0',
      'mountain:0.5,0.9,0.5,0',
    ]);
    expect(result.report).toMatchObject({ endpointsSnappedToLines: 1, tJunctionsSplit: 1 });
    expect(result.report.moves[0]).toMatchObject({
      step: 'snap-to-line',
      from: [0.5, 0.002],
      to: [0.5, 0],
    });
  });

  it('splits two lines that cross', () => {
    const result = cleanUp([seg([0, 0], [1, 1]), seg([1, 0], [0, 1], 'valley')], unit);
    expect(listed(result.segments)).toEqual([
      'mountain:0,0,0.5,0.5',
      'mountain:0.5,0.5,1,1',
      'valley:0.5,0.5,0,1',
      'valley:1,0,0.5,0.5',
    ]);
    expect(result.report.crossingsSplit).toBe(1);
    expect(result.report.moves).toEqual([]);
  });

  it('shares one vertex among three lines through one point', () => {
    const result = cleanUp(
      [seg([0, 0], [1, 1]), seg([1, 0], [0, 1]), seg([0.5, 0], [0.5, 1])],
      unit
    );
    expect(result.report.crossingsSplit).toBe(1);
    expect(new Set(result.segments.flatMap((s) => [`${s.a}`, `${s.b}`])).size).toBe(7);
  });

  it('merges duplicates and overlapping collinear pieces', () => {
    const result = cleanUp(
      [seg([0, 0.5], [0.6, 0.5]), seg([0.6, 0.5], [0, 0.5]), seg([0.3, 0.5], [1, 0.5])],
      unit
    );
    expect(listed(result.segments)).toEqual(['mountain:0,0.5,1,0.5']);
    expect(result.report.duplicatesMerged).toBeGreaterThan(0);
  });

  it('keeps the stronger meaning of two that overlap, and leaves a mountain on a valley unassigned', () => {
    const border = cleanUp(
      [
        seg([0, 0], [1, 0], 'border'),
        seg([0, 0], [1, 0], 'mountain'),
        seg([0, 0], [1, 0], 'auxiliary'),
      ],
      unit
    );
    expect(listed(border.segments)).toEqual(['border:0,0,1,0']);
    expect(border.report.conflicts).toBe(0);
    const clash = cleanUp(
      [seg([0, 0.5], [1, 0.5], 'mountain'), seg([0, 0.5], [1, 0.5], 'valley')],
      unit
    );
    expect(listed(clash.segments)).toEqual(['unassigned:0,0.5,1,0.5']);
    expect(clash.report.conflicts).toBe(1);
  });

  it('joins collinear pieces of one meaning that nothing else meets, and keeps a vertex another line meets', () => {
    const plain = cleanUp([seg([0, 0.5], [0.4, 0.5]), seg([0.4, 0.5], [1, 0.5])], unit);
    expect(listed(plain.segments)).toEqual(['mountain:0,0.5,1,0.5']);
    expect(plain.report.collinearVertices).toBe(1);
    const met = cleanUp(
      [seg([0, 0.5], [0.4, 0.5]), seg([0.4, 0.5], [1, 0.5]), seg([0.4, 0.5], [0.4, 0])],
      unit
    );
    expect(met.segments).toHaveLength(3);
    const mixed = cleanUp([seg([0, 0.5], [0.4, 0.5]), seg([0.4, 0.5], [1, 0.5], 'valley')], unit);
    expect(mixed.segments).toHaveLength(2);
  });

  it('drops ignored strokes and lines that collapse, and counts both', () => {
    const result = cleanUp(
      [
        seg([0, 0], [1, 0], 'ignore'),
        seg([0.5, 0.5], [0.5004, 0.5]),
        seg([0, 1], [1, 1], 'border'),
      ],
      unit
    );
    expect(listed(result.segments)).toEqual(['border:0,1,1,1']);
    expect(result.report).toMatchObject({ input: 3, ignored: 1, degenerate: 1, output: 1 });
  });

  it('writes unassigned creases as U and auxiliary lines as F', () => {
    const fold = JSON.parse(
      toFoldText(
        cleanUp([seg([0, 0], [1, 1], 'unassigned'), seg([1, 0], [0, 1], 'auxiliary')], unit)
          .segments
      )
    ) as { edges_assignment: string[] };
    expect(fold.edges_assignment.sort()).toEqual(['F', 'F', 'U', 'U']);
  });
});
