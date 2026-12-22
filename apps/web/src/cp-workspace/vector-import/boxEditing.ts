import { orderCorners, type Corners } from './geometry';
import type { Point } from './vectorTypes';

/**
 * Move one corner of the box to `pointer`, the opposite corner staying put.
 *
 * The box stays a rectangle with the sides it had: the pointer is read along the
 * box's own two directions, so a box that is turned stays turned. The pointer is
 * first held inside the page, so a drag that leaves the picture cannot take the
 * box off it, and the corner keeps at least `minSide` from the opposite one on
 * each axis, on the side it was already on.
 */
export function dragCorner(
  corners: Corners,
  index: number,
  pointer: Point,
  page: { width: number; height: number },
  minSide: number
): Corners {
  const [c0, c1, , c3] = corners;
  const uLen = Math.hypot(c1[0] - c0[0], c1[1] - c0[1]) || 1;
  const vLen = Math.hypot(c3[0] - c0[0], c3[1] - c0[1]) || 1;
  const u: Point = [(c1[0] - c0[0]) / uLen, (c1[1] - c0[1]) / uLen];
  const v: Point = [(c3[0] - c0[0]) / vLen, (c3[1] - c0[1]) / vLen];
  const anchor = corners[(index + 2) % 4];
  const read = (p: Point, axis: Point) =>
    (p[0] - anchor[0]) * axis[0] + (p[1] - anchor[1]) * axis[1];
  const held: Point = [
    Math.min(Math.max(pointer[0], 0), page.width),
    Math.min(Math.max(pointer[1], 0), page.height),
  ];
  const keep = (value: number, side: number) =>
    Math.abs(value) >= minSide ? value : (side < 0 ? -1 : 1) * minSide;
  const along = keep(read(held, u), read(corners[index], u));
  const across = keep(read(held, v), read(corners[index], v));
  const at = (a: number, b: number): Point => [
    anchor[0] + u[0] * a + v[0] * b,
    anchor[1] + u[1] * a + v[1] * b,
  ];
  return orderCorners([at(0, 0), at(along, 0), at(along, across), at(0, across)]);
}

/** The corner nearest `point`, if one is within `reach`. */
export function cornerNear(corners: Corners, point: Point, reach: number): number | null {
  let best: number | null = null;
  let bestDistance = reach;
  corners.forEach((corner, i) => {
    const d = Math.hypot(corner[0] - point[0], corner[1] - point[1]);
    if (d <= bestDistance) {
      best = i;
      bestDistance = d;
    }
  });
  return best;
}

/**
 * A pointer position as a point of the page, for a picture shown in `rect` (its
 * element's box on screen) that is the page scaled to fit, edge to edge.
 */
export function clientToPage(
  rect: { left: number; top: number; width: number; height: number },
  page: { width: number; height: number },
  client: { x: number; y: number }
): Point {
  return [
    ((client.x - rect.left) / Math.max(rect.width, 1e-9)) * page.width,
    ((client.y - rect.top) / Math.max(rect.height, 1e-9)) * page.height,
  ];
}
