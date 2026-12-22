import { describe, expect, it } from 'vitest';
import { clientToPage, cornerNear, dragCorner } from './boxEditing';
import type { Corners } from './geometry';
import type { Point } from './vectorTypes';

const page = { width: 500, height: 400 };
const square: Corners = [
  [100, 100],
  [300, 100],
  [300, 300],
  [100, 300],
];

function turned(degrees: number): Corners {
  const r = (degrees * Math.PI) / 180;
  const at = (x: number, y: number): Point => [
    250 + x * Math.cos(r) - y * Math.sin(r),
    200 + x * Math.sin(r) + y * Math.cos(r),
  ];
  return [at(-100, -60), at(100, -60), at(100, 60), at(-100, 60)];
}

describe('dragCorner', () => {
  it('moves one corner and keeps the opposite one', () => {
    const next = dragCorner(square, 2, [350, 340], page, 10);
    expect(next).toEqual([
      [100, 100],
      [350, 100],
      [350, 340],
      [100, 340],
    ]);
  });

  it('keeps a turned box a rectangle with the same turn', () => {
    const box = turned(20);
    const next = dragCorner(box, 0, [box[0][0] - 25, box[0][1] + 10], page, 10);
    const side = (a: Point, b: Point) => [b[0] - a[0], b[1] - a[1]];
    const [u, v] = [side(next[0], next[1]), side(next[0], next[3])];
    expect(u[0] * v[0] + u[1] * v[1]).toBeCloseTo(0, 6);
    expect((Math.atan2(u[1], u[0]) * 180) / Math.PI).toBeCloseTo(20, 6);
    expect(next[2][0]).toBeCloseTo(box[2][0], 6);
    expect(next[2][1]).toBeCloseTo(box[2][1], 6);
  });

  it('holds the pointer inside the page', () => {
    const next = dragCorner(square, 2, [900, -50], page, 10);
    expect(Math.max(...next.map((p) => p[0]))).toBe(500);
    expect(Math.min(...next.map((p) => p[1]))).toBe(0);
  });

  it('keeps the box a minimum size, on the side the corner was on', () => {
    const next = dragCorner(square, 2, [101, 101], page, 20);
    expect(next).toEqual([
      [100, 100],
      [120, 100],
      [120, 120],
      [100, 120],
    ]);
  });
});

describe('cornerNear and clientToPage', () => {
  it('finds the corner within reach and none beyond it', () => {
    expect(cornerNear(square, [104, 98], 10)).toBe(0);
    expect(cornerNear(square, [200, 200], 10)).toBeNull();
  });

  it('reads a pointer as a page point for a picture that fills its element', () => {
    const rect = { left: 10, top: 20, width: 250, height: 200 };
    expect(clientToPage(rect, page, { x: 135, y: 120 })).toEqual([250, 200]);
  });
});
