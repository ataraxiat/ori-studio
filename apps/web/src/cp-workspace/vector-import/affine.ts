import type { Point } from './vectorTypes';

/** `[a, b, c, d, e, f]`: x' = a x + c y + e, y' = b x + d y + f. SVG and PDF agree on this. */
export type Matrix = readonly [number, number, number, number, number, number];

export const IDENTITY: Matrix = [1, 0, 0, 1, 0, 0];

/** The matrix that applies `local` first and `parent` second. */
export function compose(parent: Matrix, local: Matrix): Matrix {
  const [a1, b1, c1, d1, e1, f1] = parent;
  const [a2, b2, c2, d2, e2, f2] = local;
  return [
    a1 * a2 + c1 * b2,
    b1 * a2 + d1 * b2,
    a1 * c2 + c1 * d2,
    b1 * c2 + d1 * d2,
    a1 * e2 + c1 * f2 + e1,
    b1 * e2 + d1 * f2 + f1,
  ];
}

export function applyMatrix(m: Matrix, [x, y]: Point): Point {
  return [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]];
}

/** The factor lengths are scaled by on average: the geometric mean of the two axis scales. */
export function matrixScale(m: Matrix): number {
  return Math.sqrt(Math.abs(m[0] * m[3] - m[1] * m[2]));
}

export function translation(tx: number, ty: number): Matrix {
  return [1, 0, 0, 1, tx, ty];
}

export function scaling(sx: number, sy: number): Matrix {
  return [sx, 0, 0, sy, 0, 0];
}

export function rotation(degrees: number): Matrix {
  const r = (degrees * Math.PI) / 180;
  const cos = Math.cos(r);
  const sin = Math.sin(r);
  return [cos, sin, -sin, cos, 0, 0];
}

export function skewing(degreesX: number, degreesY: number): Matrix {
  return [1, Math.tan((degreesY * Math.PI) / 180), Math.tan((degreesX * Math.PI) / 180), 1, 0, 0];
}

export function isFiniteMatrix(m: Matrix): boolean {
  return m.every(Number.isFinite);
}
