import type { Point } from './vectorTypes';

export interface ThinLine {
  a: Point;
  b: Point;
  width: number;
}

/** A filled rectangle at least this many times longer than it is thick reads as a line. */
const MIN_ASPECT = 3;

/**
 * Some drawing programs write a stroke as a filled rectangle. Read a closed
 * four-cornered path that is a rectangle of any orientation and thinner than
 * `maxThickness` as the line down its middle.
 */
export function thinRectangleAsLine(
  points: readonly Point[],
  maxThickness: number
): ThinLine | null {
  const corners =
    points.length === 5 && samePoint(points[0], points[4]) ? points.slice(0, 4) : points;
  if (corners.length !== 4) return null;
  const [p0, p1, p2, p3] = corners;
  const e0 = [p1[0] - p0[0], p1[1] - p0[1]];
  const e1 = [p2[0] - p1[0], p2[1] - p1[1]];
  const e2 = [p3[0] - p2[0], p3[1] - p2[1]];
  const e3 = [p0[0] - p3[0], p0[1] - p3[1]];
  const l0 = Math.hypot(e0[0], e0[1]);
  const l1 = Math.hypot(e1[0], e1[1]);
  const long = Math.max(l0, l1);
  if (long === 0) return null;
  const slack = 1e-3 * long + 1e-9;
  if (Math.hypot(e0[0] + e2[0], e0[1] + e2[1]) > slack) return null;
  if (Math.hypot(e1[0] + e3[0], e1[1] + e3[1]) > slack) return null;
  if (Math.abs(e0[0] * e1[0] + e0[1] * e1[1]) > 1e-3 * l0 * l1 + 1e-9) return null;
  const thickness = Math.min(l0, l1);
  if (thickness > maxThickness || long < MIN_ASPECT * thickness) return null;
  const mid = (p: Point, q: Point): Point => [(p[0] + q[0]) / 2, (p[1] + q[1]) / 2];
  const [a, b] = l0 >= l1 ? [mid(p3, p0), mid(p1, p2)] : [mid(p0, p1), mid(p2, p3)];
  return { a, b, width: thickness };
}

function samePoint(p: Point, q: Point): boolean {
  return Math.abs(p[0] - q[0]) < 1e-9 && Math.abs(p[1] - q[1]) < 1e-9;
}

/** The thickest a filled rectangle may be and still count as a line, on a page this big. */
export function thinFillLimit(pageWidth: number, pageHeight: number): number {
  return Math.max(2, 0.004 * Math.max(pageWidth, pageHeight));
}
