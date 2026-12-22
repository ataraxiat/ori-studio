// @vitest-environment jsdom
import { describe, expect, it } from 'vitest';
import { applyMatrix, compose, type Matrix } from './affine';
import { cleanUp, type CleanSegment } from './cleanUp';
import { toFoldText } from './foldText';
import { readSvgVector } from './svgReader';
import {
  boundsOfPoints,
  pageToDocument,
  pixelInDocument,
  placementOnPaper,
  underlayBox,
  underlayFrame,
} from './underlayFrame';
import type { Corners } from './geometry';
import { fixtureText, importThrough } from './testSupport';
import type { Point } from './vectorTypes';

/** What the kernel does to a FOLD (`normalize_imported_fold_lines`), then where Import (Add) lands it. */
function kernelPlaces(segments: readonly CleanSegment[], shift: Point) {
  const fold = JSON.parse(toFoldText(segments)) as { vertices_coords: Point[] };
  const imported = boundsOfPoints(fold.vertices_coords)!;
  const scale = 400 / (imported.maxY - imported.minY);
  const to = (p: Point): Point => [
    (p[0] - imported.minX) * scale - 200 + shift[0],
    (p[1] - imported.minY) * scale - 200 + shift[1],
  ];
  return { imported, placed: boundsOfPoints(fold.vertices_coords.map(to))!, to };
}

const close = (a: Point, b: Point, digits = 6) => {
  expect(a[0]).toBeCloseTo(b[0], digits);
  expect(a[1]).toBeCloseTo(b[1], digits);
};

describe('the picture under an imported pattern', () => {
  it('puts a turned, scaled page picture on the paper corners the kernel placed', () => {
    const page = readSvgVector(fixtureText('kabuto-styled.svg'));
    const { best, cleaned } = importThrough(page);
    const [c0, c1] = best.corners;
    expect((Math.atan2(c1[1] - c0[1], c1[0] - c0[0]) * 180) / Math.PI).toBeCloseTo(20, 4);

    const { imported, placed } = kernelPlaces(cleaned.segments, [137, -41]);
    const placement = placementOnPaper(imported, placed)!;
    expect(placement[0]).toBeCloseTo(400, 6);

    // The box's own corners land on the corners of the imported paper.
    const paperCorners: Point[] = [
      [placed.minX, placed.minY],
      [placed.maxX, placed.minY],
      [placed.maxX, placed.maxY],
      [placed.minX, placed.maxY],
    ];
    best.corners.forEach((corner, i) =>
      close(pageToDocument(cleaned.pageToPaper, placement, corner), paperCorners[i])
    );

    // And the picture as the annotation shows it agrees, pixel for pixel, with the same chain.
    const frame = underlayFrame(cleaned.pageToPaper, cleaned.paper);
    const box = underlayBox(frame, placement);
    expect(box.rotation).toBe(0);
    for (const corner of best.corners) {
      const pixel = applyMatrix(frame.pageToPixels, corner);
      close(
        pixelInDocument(frame, box, pixel),
        pageToDocument(cleaned.pageToPaper, placement, corner),
        4
      );
    }
    expect(Math.max(frame.width, frame.height)).toBe(2048);
  });

  it('keeps a stroke of the page on its crease', () => {
    const page = readSvgVector(fixtureText('kabuto-styled.svg'));
    const { inBox, cleaned } = importThrough(page);
    const { imported, placed, to } = kernelPlaces(cleaned.segments, [0, 0]);
    const placement = placementOnPaper(imported, placed)!;
    const frame = underlayFrame(cleaned.pageToPaper, cleaned.paper);
    const box = underlayBox(frame, placement);
    const documentSegments = cleaned.segments.map((s) => [to(s.a), to(s.b)]);
    const worst = Math.max(
      ...inBox.map((stroke) => {
        const seen = [stroke.a, stroke.b].map((p) =>
          pixelInDocument(frame, box, applyMatrix(frame.pageToPixels, p))
        );
        return Math.max(
          ...seen.map((p) =>
            Math.min(...documentSegments.map(([a, b]) => distanceToSegment(p, a, b)))
          )
        );
      })
    );
    // Within a quarter of a percent of the paper's side: the clean-up's own tolerance is 0.3%.
    expect(worst).toBeLessThan(0.003 * 400);
  });

  it('stays aligned when the box is rotated, scaled and nudged to a square', () => {
    // A box 3.7 times the unit square, turned 33 degrees, 1% taller than wide: the clean-up
    // forces it square, so the map from page to paper is not a similarity.
    const turn = (33 * Math.PI) / 180;
    const to = (x: number, y: number): Point => [
      300 + 3.7 * (Math.cos(turn) * x - Math.sin(turn) * y),
      80 + 3.7 * (Math.sin(turn) * x + Math.cos(turn) * y),
    ];
    const corners: Corners = [to(0, 0), to(1, 0), to(1, 1.01), to(0, 1.01)];
    const strokes = [
      { a: to(0, 0), b: to(1, 0), meaning: 'border' as const },
      { a: to(1, 0), b: to(1, 1.01), meaning: 'border' as const },
      { a: to(1, 1.01), b: to(0, 1.01), meaning: 'border' as const },
      { a: to(0, 1.01), b: to(0, 0), meaning: 'border' as const },
      { a: to(0, 0), b: to(1, 1.01), meaning: 'mountain' as const },
    ];
    const cleaned = cleanUp(strokes, corners);
    expect(cleaned.paper).toEqual({ width: 1, height: 1 });
    const { imported, placed } = kernelPlaces(cleaned.segments, [100, 0]);
    const placement = placementOnPaper(imported, placed)!;
    const frame = underlayFrame(cleaned.pageToPaper, cleaned.paper, { margin: 0.1 });
    const box = underlayBox(frame, placement);
    const expected: Point[] = [
      [placed.minX, placed.minY],
      [placed.maxX, placed.minY],
      [placed.maxX, placed.maxY],
      [placed.minX, placed.maxY],
    ];
    corners.forEach((corner, i) => {
      close(pageToDocument(cleaned.pageToPaper, placement, corner), expected[i], 5);
      close(pixelInDocument(frame, box, applyMatrix(frame.pageToPixels, corner)), expected[i], 4);
    });
  });

  it('makes the frame from the paper and a margin, and refuses a paper with no extent', () => {
    const identity: Matrix = [1, 0, 0, 1, 0, 0];
    const frame = underlayFrame(
      identity,
      { width: 1, height: 0.5 },
      { margin: 0.1, maxDimension: 120 }
    );
    expect(frame.paperRect).toEqual({ minX: -0.1, minY: -0.1, maxX: 1.1, maxY: 0.6 });
    expect([frame.width, frame.height]).toEqual([120, 70]);
    expect(applyMatrix(frame.pageToPixels, [0, 0])).toEqual([10, 10]);
    expect(
      placementOnPaper(
        { minX: 0, minY: 0, maxX: 0, maxY: 0 },
        { minX: 0, minY: 0, maxX: 1, maxY: 1 }
      )
    ).toBeNull();
    expect(compose(identity, identity)).toEqual(identity);
  });
});

function distanceToSegment(p: Point, a: Point, b: Point): number {
  const dx = b[0] - a[0];
  const dy = b[1] - a[1];
  const t = Math.max(
    0,
    Math.min(1, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy))
  );
  return Math.hypot(p[0] - (a[0] + t * dx), p[1] - (a[1] + t * dy));
}
