import { describe, expect, it } from 'vitest';
import { parsePathData } from './svgPath';

const points = (d: string) =>
  parsePathData(d).subpaths.map((s) => ({ points: s.points, closed: s.closed }));

describe('parsePathData', () => {
  it('reads absolute and relative lines, with implicit repeats', () => {
    expect(points('M0 0 10 0 10 10 m5 0 l1 1 2 2')).toEqual([
      {
        points: [
          [0, 0],
          [10, 0],
          [10, 10],
        ],
        closed: false,
      },
      {
        points: [
          [15, 10],
          [16, 11],
          [18, 13],
        ],
        closed: false,
      },
    ]);
  });

  it('closes a subpath and starts the next from where it began', () => {
    expect(points('M10 10 L20 10 L20 20 Z L30 30')).toEqual([
      {
        points: [
          [10, 10],
          [20, 10],
          [20, 20],
        ],
        closed: true,
      },
      {
        points: [
          [10, 10],
          [30, 30],
        ],
        closed: false,
      },
    ]);
  });

  it('reads H and V in both cases', () => {
    expect(points('M1 1 H5 v4 h-2 V0')).toEqual([
      {
        points: [
          [1, 1],
          [5, 1],
          [5, 5],
          [3, 5],
          [3, 0],
        ],
        closed: false,
      },
    ]);
  });

  it('counts each curve command and breaks the subpath around it', () => {
    const parsed = parsePathData('M0 0 L5 0 C5 5 10 5 10 0 S15 -5 20 0 L25 0 Q27 3 30 0 T40 0');
    expect(parsed.curves).toBe(4);
    expect(parsed.subpaths.map((s) => s.points)).toEqual([
      [
        [0, 0],
        [5, 0],
      ],
      [
        [20, 0],
        [25, 0],
      ],
    ]);
  });

  it('draws the closing line of a subpath that ended on a curve', () => {
    const parsed = parsePathData('M0 0 L10 0 C10 5 5 5 0 5 Z');
    expect(parsed.curves).toBe(1);
    expect(parsed.subpaths.map((s) => s.points)).toEqual([
      [
        [0, 0],
        [10, 0],
      ],
      [
        [0, 5],
        [0, 0],
      ],
    ]);
  });

  it('reads numbers run together, with exponents, and arc flags without separators', () => {
    expect(points('M1e1-2.5.5.5')).toEqual([
      {
        points: [
          [10, -2.5],
          [0.5, 0.5],
        ],
        closed: false,
      },
    ]);
    expect(points('M0 0l1e1,0-1e-1 0')).toEqual([
      {
        points: [
          [0, 0],
          [10, 0],
          [9.9, 0],
        ],
        closed: false,
      },
    ]);
    expect(parsePathData('M0 0a2 2 0 1110 0').curves).toBe(1);
  });

  it('stops at the first error, keeping what came before', () => {
    expect(points('M0 0 L10 0 L10 x L20 20')).toEqual([
      {
        points: [
          [0, 0],
          [10, 0],
        ],
        closed: false,
      },
    ]);
    expect(points('L10 0 M0 0 L5 5')).toEqual([]);
    expect(points('')).toEqual([]);
  });
});
