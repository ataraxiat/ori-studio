import type { Point, VectorPage, VectorStroke } from './vectorTypes';

/**
 * A box on the page as its four corners in reading order: top-left, top-right,
 * bottom-right, bottom-left, for a box turned by less than 45 degrees either
 * way. The page is y down, so the order runs clockwise on screen.
 */
export type Corners = readonly [Point, Point, Point, Point];

export function distance(p: Point, q: Point): number {
  return Math.hypot(q[0] - p[0], q[1] - p[1]);
}

export function strokeLength(s: { a: Point; b: Point }): number {
  return distance(s.a, s.b);
}

/** The distance from `p` to the nearest point of the segment `a`-`b`. */
export function distanceToSegment(p: Point, a: Point, b: Point): number {
  const dx = b[0] - a[0];
  const dy = b[1] - a[1];
  const len2 = dx * dx + dy * dy;
  const t =
    len2 === 0 ? 0 : Math.max(0, Math.min(1, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2));
  return Math.hypot(p[0] - (a[0] + t * dx), p[1] - (a[1] + t * dy));
}

function properlyCross(a: Point, b: Point, c: Point, d: Point): boolean {
  const side = (p: Point, q: Point, r: Point) =>
    (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
  return side(a, b, c) * side(a, b, d) < 0 && side(c, d, a) * side(c, d, b) < 0;
}

/** The distance between two segments: zero when they cross. */
export function segmentDistance(a: Point, b: Point, c: Point, d: Point): number {
  if (properlyCross(a, b, c, d)) return 0;
  return Math.min(
    distanceToSegment(a, c, d),
    distanceToSegment(b, c, d),
    distanceToSegment(c, a, b),
    distanceToSegment(d, a, b)
  );
}

export function pageCorners(page: Pick<VectorPage, 'width' | 'height'>): Corners {
  return [
    [0, 0],
    [page.width, 0],
    [page.width, page.height],
    [0, page.height],
  ];
}

/** Four points in reading order (see {@link Corners}), whatever order they came in. */
export function orderCorners(points: readonly Point[]): Corners {
  const cx = points.reduce((sum, p) => sum + p[0], 0) / points.length;
  const cy = points.reduce((sum, p) => sum + p[1], 0) / points.length;
  const clockwise = [...points].sort(
    (p, q) => Math.atan2(p[1] - cy, p[0] - cx) - Math.atan2(q[1] - cy, q[0] - cx)
  );
  for (let k = 0; k < clockwise.length; k++) {
    const p = clockwise[k];
    const q = clockwise[(k + 1) % clockwise.length];
    const turn = Math.atan2(q[1] - p[1], q[0] - p[0]);
    if (turn >= -Math.PI / 4 - 1e-9 && turn < Math.PI / 4 - 1e-9) {
      return [0, 1, 2, 3].map((i) => clockwise[(k + i) % 4]) as unknown as Corners;
    }
  }
  return clockwise as unknown as Corners;
}

export interface BoxFrame {
  /** Box coordinates: (0, 0) at the first corner, (1, 0) at the second, (0, 1) at the fourth. */
  toBox(p: Point): Point;
  toPage(box: Point): Point;
  /** Side lengths in page units: along the first-to-second corner and along the first-to-fourth. */
  width: number;
  height: number;
}

export function boxFrame(corners: Corners): BoxFrame {
  const [c0, c1, , c3] = corners;
  const ux = c1[0] - c0[0];
  const uy = c1[1] - c0[1];
  const vx = c3[0] - c0[0];
  const vy = c3[1] - c0[1];
  const det = ux * vy - uy * vx || 1e-12;
  return {
    toBox: (p) => {
      const dx = p[0] - c0[0];
      const dy = p[1] - c0[1];
      return [(dx * vy - dy * vx) / det, (ux * dy - uy * dx) / det];
    },
    toPage: ([s, t]) => [c0[0] + s * ux + t * vx, c0[1] + s * uy + t * vy],
    width: Math.hypot(ux, uy),
    height: Math.hypot(vx, vy),
  };
}

/** How far outside a box an endpoint may be and still count as inside it, on a page this big. */
export function boxMargin(page: Pick<VectorPage, 'width' | 'height'>): number {
  return Math.max(0.05, 0.003 * Math.hypot(page.width, page.height));
}

/** The strokes with both ends inside the box, which may be turned. Nothing is cut at its edge. */
export function strokesInBox(
  page: Pick<VectorPage, 'width' | 'height' | 'strokes'>,
  corners: Corners,
  margin: number = boxMargin(page)
): VectorStroke[] {
  const frame = boxFrame(corners);
  const ms = margin / Math.max(frame.width, 1e-9);
  const mt = margin / Math.max(frame.height, 1e-9);
  const inside = (p: Point) => {
    const [s, t] = frame.toBox(p);
    return s >= -ms && s <= 1 + ms && t >= -mt && t <= 1 + mt;
  };
  return page.strokes.filter((stroke) => inside(stroke.a) && inside(stroke.b));
}
