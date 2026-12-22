import { describe, expect, it } from 'vitest';
import { findCreasePatterns, strokesInBox } from './creasePatternFinder';
import { distance } from './geometry';
import { kabutoReference, page, stroke } from './testSupport';
import type { Point, VectorStroke } from './vectorTypes';

type Place = (p: Point) => Point;
const placed = (place: Place, color = '#000000'): VectorStroke[] =>
  kabutoReference().map((s) => stroke(place(s.a), place(s.b), { color }));

const scaleBy =
  (size: number, x: number, y: number): Place =>
  (p) => [x + p[0] * size, y + p[1] * size];
const turnedBy = (degrees: number, size: number, cx: number, cy: number): Place => {
  const r = (degrees * Math.PI) / 180;
  return (p) => {
    const dx = (p[0] - 0.5) * size;
    const dy = (p[1] - 0.5) * size;
    return [cx + dx * Math.cos(r) - dy * Math.sin(r), cy + dx * Math.sin(r) + dy * Math.cos(r)];
  };
};

const near = (p: Point, q: Point, tol = 1e-6) => expect(distance(p, q)).toBeLessThan(tol);

describe('findCreasePatterns', () => {
  it('finds an outline drawn as many separate pieces, in reading order', () => {
    const found = findCreasePatterns(page(placed(scaleBy(300, 100, 80))));
    const [c0, c1, c2, c3] = found[0].corners;
    near(c0, [100, 80]);
    near(c1, [400, 80]);
    near(c2, [400, 380]);
    near(c3, [100, 380]);
    expect(found[0].evidence).toMatchObject({
      kind: 'outline',
      enclosed: 20,
      connected: 20,
      area: 90000,
    });
  });

  it('finds an outline made of four plain lines around a few creases', () => {
    const lines = [
      stroke([50, 50], [250, 50]),
      stroke([250, 50], [250, 250]),
      stroke([250, 250], [50, 250]),
      stroke([50, 250], [50, 50]),
      stroke([50, 50], [250, 250]),
      stroke([250, 50], [50, 250]),
      stroke([150, 50], [150, 250]),
      stroke([50, 150], [250, 150]),
    ];
    const [best] = findCreasePatterns(page(lines));
    expect(best.evidence).toMatchObject({ kind: 'outline', enclosed: 4, connected: 4 });
  });

  it('finds a rectangle that is not square', () => {
    const wide: Place = (p) => [60 + p[0] * 400, 100 + p[1] * 200];
    const [best] = findCreasePatterns(page(placed(wide)));
    near(best.corners[2], [460, 300]);
  });

  it.each([30, -30, 12])(
    "finds an outline turned %i degrees and keeps the page's reading order",
    (degrees) => {
      const place = turnedBy(degrees, 300, 250, 250);
      const [best] = findCreasePatterns(page(placed(place)));
      expect(best.evidence.kind).toBe('outline');
      const expected = (
        [
          [0, 0],
          [1, 0],
          [1, 1],
          [0, 1],
        ] as Point[]
      ).map(place);
      best.corners.forEach((c, i) => near(c, expected[i], 1e-4));
      const [c0, c1] = best.corners;
      expect(Math.atan2(c1[1] - c0[1], c1[0] - c0[0])).toBeCloseTo((degrees * Math.PI) / 180, 5);
    }
  );

  it('starts from the corner that keeps the first side nearest to level, past 45 degrees', () => {
    const place = turnedBy(60, 300, 250, 250);
    const [best] = findCreasePatterns(page(placed(place)));
    const [c0, c1] = best.corners;
    expect((Math.atan2(c1[1] - c0[1], c1[0] - c0[0]) * 180) / Math.PI).toBeCloseTo(-30, 4);
    near(c0, place([0, 1]), 1e-4);
  });

  it('tolerates ends that miss by a little and a border pieced from overlapping lines', () => {
    const strokes = placed(scaleBy(300, 100, 100)).map((s, i) => ({
      ...s,
      a: [s.a[0] + ((i * 7) % 5) * 0.04, s.a[1] - ((i * 3) % 4) * 0.05] as Point,
    }));
    strokes.push(stroke([100, 100], [250, 100]), stroke([200, 100], [400, 100]));
    const [best] = findCreasePatterns(page(strokes));
    expect(best.evidence.kind).toBe('outline');
    near(best.corners[0], [100, 100], 0.3);
    near(best.corners[2], [400, 400], 0.3);
  });

  it('ranks by connected segments and offers every outline', () => {
    const square = [
      stroke([350, 50], [450, 50]),
      stroke([450, 50], [450, 150]),
      stroke([450, 150], [350, 150]),
      stroke([350, 150], [350, 50]),
      stroke([350, 50], [450, 150]),
      stroke([450, 50], [350, 150]),
      stroke([400, 50], [400, 150]),
      stroke([350, 100], [450, 100]),
    ];
    const found = findCreasePatterns(page([...square, ...placed(scaleBy(300, 20, 20))], 500, 400));
    const connected = found.map((c) => c.evidence.connected);
    expect(connected).toEqual([...connected].sort((p, q) => q - p));
    near(found[0].corners[0], [20, 20]);
    const smaller = found.find((c) => distance(c.corners[0], [350, 50]) < 1e-6);
    expect(smaller?.evidence).toMatchObject({ enclosed: 4, connected: 4 });
  });

  it('breaks a tie between equal patterns by size', () => {
    const found = findCreasePatterns(
      page([...placed(scaleBy(100, 20, 20)), ...placed(scaleBy(260, 200, 20))], 500, 300)
    );
    expect(found.slice(0, 2).map((c) => c.evidence.area)).toEqual([260 * 260, 100 * 100]);
  });

  it('does not count strokes that only sit inside the box', () => {
    const outline = [
      stroke([50, 50], [250, 50]),
      stroke([250, 50], [250, 250]),
      stroke([250, 250], [50, 250]),
      stroke([50, 250], [50, 50]),
      stroke([50, 50], [250, 250]),
      stroke([250, 50], [50, 250]),
      stroke([150, 50], [150, 250]),
      stroke([50, 150], [250, 150]),
    ];
    const loose = [
      stroke([100, 70], [110, 70]),
      stroke([80, 120], [80, 130]),
      stroke([200, 120], [210, 125]),
    ];
    const [best] = findCreasePatterns(page([...outline, ...loose]));
    expect(best.evidence).toMatchObject({ enclosed: 7, connected: 4 });
  });

  it('puts an inner outline after the outer one', () => {
    const outer = placed(scaleBy(400, 50, 50));
    const inner = [
      stroke([150, 150], [350, 150]),
      stroke([350, 150], [350, 350]),
      stroke([350, 350], [150, 350]),
      stroke([150, 350], [150, 150]),
    ];
    const found = findCreasePatterns(page([...outer, ...inner]));
    expect(found.length).toBeGreaterThanOrEqual(1);
    near(found[0].corners[0], [50, 50]);
  });

  it('stands in the whole page when there is no outline', () => {
    const scattered = [
      stroke([10, 10], [200, 40]),
      stroke([50, 300], [480, 320]),
      stroke([100, 100], [130, 400]),
      stroke([300, 20], [320, 480]),
      stroke([5, 5], [400, 90]),
    ];
    const slanted = Array.from({ length: 10 }, (_, i) =>
      stroke([10 + i * 30, 10], [40 + i * 30, 300 + i * 5])
    );
    for (const strokes of [
      [],
      scattered,
      slanted,
      [
        stroke([50, 50], [200, 50]),
        stroke([200, 50], [200, 200]),
        stroke([200, 200], [50, 200]),
        stroke([50, 200], [50, 50]),
      ],
    ]) {
      const found = findCreasePatterns(page(strokes, 600, 400));
      expect(found).toHaveLength(1);
      expect(found[0].evidence.kind).toBe('page');
      expect(found[0].corners).toEqual([
        [0, 0],
        [600, 0],
        [600, 400],
        [0, 400],
      ]);
    }
  });
});

describe('strokesInBox', () => {
  const frame = page([
    stroke([10, 10], [90, 10]),
    stroke([10, 10], [110, 10]),
    stroke([50, 50], [60, 60]),
    stroke([-5, 50], [50, 50]),
    stroke([20, 20], [20.04, 20]),
  ]);
  const box: [Point, Point, Point, Point] = [
    [0, 0],
    [100, 0],
    [100, 100],
    [0, 100],
  ];

  it('keeps strokes with both ends inside, and drops one that crosses the edge', () => {
    expect(strokesInBox(frame, box).map((s) => s.order)).toEqual([0, 2, 4]);
  });

  it('works in a turned box', () => {
    const turned = page(
      [stroke([100, 0], [100, 100]), stroke([50, 71], [50, 72]), stroke([0, 0], [10, 0])],
      200,
      200
    );
    const tilted: [Point, Point, Point, Point] = [
      [100, 0],
      [200, 100],
      [100, 200],
      [0, 100],
    ];
    expect(strokesInBox(turned, tilted).map((s) => s.order)).toEqual([0, 1]);
  });
});
