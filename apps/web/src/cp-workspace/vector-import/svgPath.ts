import type { Point } from './vectorTypes';

export interface Subpath {
  points: Point[];
  /** True when a `Z` joined the last point back to the first. */
  closed: boolean;
}

export interface ParsedPath {
  subpaths: Subpath[];
  /** Curve and arc segments, which are counted and not drawn. */
  curves: number;
}

const ARG_COUNT: Readonly<Record<string, number>> = {
  m: 2,
  l: 2,
  h: 1,
  v: 1,
  c: 6,
  s: 4,
  q: 4,
  t: 2,
  a: 7,
  z: 0,
};

const NUMBER = /[+-]?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?/y;

/**
 * Path data as straight subpaths. A curve breaks the subpath where it starts
 * and a new one begins where it ends, so no chord is drawn across it. Parsing
 * stops at the first error, as a renderer draws up to it.
 */
export function parsePathData(d: string): ParsedPath {
  const subpaths: Subpath[] = [];
  let curves = 0;
  const open: { current: Subpath | null } = { current: null };
  let broken = false;
  let cx = 0;
  let cy = 0;
  let sx = 0;
  let sy = 0;
  let pos = 0;

  const skipSeparators = () => {
    while (pos < d.length && /[\s,]/.test(d[pos])) pos++;
  };
  const readNumber = (): number | null => {
    skipSeparators();
    NUMBER.lastIndex = pos;
    const match = NUMBER.exec(d);
    if (!match) return null;
    pos = NUMBER.lastIndex;
    return Number(match[0]);
  };
  const readFlag = (): number | null => {
    skipSeparators();
    const c = d[pos];
    if (c !== '0' && c !== '1') return null;
    pos++;
    return Number(c);
  };
  const begin = (x: number, y: number) => {
    open.current = { points: [[x, y]], closed: false };
    subpaths.push(open.current);
  };
  const lineTo = (x: number, y: number) => {
    if (!open.current) begin(cx, cy);
    open.current!.points.push([x, y]);
    cx = x;
    cy = y;
  };
  const curveTo = (x: number, y: number) => {
    curves++;
    cx = x;
    cy = y;
    begin(x, y);
    broken = true;
  };

  let command = '';
  let first = true;
  while (true) {
    skipSeparators();
    if (pos >= d.length) break;
    const c = d[pos];
    if (/[a-zA-Z]/.test(c)) {
      if (!(c.toLowerCase() in ARG_COUNT)) break;
      command = c;
      pos++;
      if (first && c !== 'M' && c !== 'm') break;
    } else if (command === '' || command.toLowerCase() === 'z') {
      break;
    } else if (command === 'M') {
      command = 'L';
    } else if (command === 'm') {
      command = 'l';
    }
    first = false;
    const lower = command.toLowerCase();
    const relative = command !== command.toUpperCase();
    if (lower === 'z') {
      if (open.current) {
        if (broken) {
          if (cx !== sx || cy !== sy)
            subpaths.push({
              points: [
                [cx, cy],
                [sx, sy],
              ],
              closed: false,
            });
        } else {
          open.current.closed = true;
        }
      }
      cx = sx;
      cy = sy;
      open.current = null;
      broken = false;
      continue;
    }
    const args: number[] = [];
    for (let i = 0; i < ARG_COUNT[lower]; i++) {
      const n = lower === 'a' && (i === 3 || i === 4) ? readFlag() : readNumber();
      if (n === null) return { subpaths: subpaths.filter((s) => s.points.length > 1), curves };
      args.push(n);
    }
    const ox = relative ? cx : 0;
    const oy = relative ? cy : 0;
    switch (lower) {
      case 'm':
        cx = args[0] + ox;
        cy = args[1] + oy;
        sx = cx;
        sy = cy;
        broken = false;
        begin(cx, cy);
        break;
      case 'l':
        lineTo(args[0] + ox, args[1] + oy);
        break;
      case 'h':
        lineTo(args[0] + ox, cy);
        break;
      case 'v':
        lineTo(cx, args[0] + oy);
        break;
      case 'c':
        curveTo(args[4] + ox, args[5] + oy);
        break;
      case 's':
      case 'q':
        curveTo(args[2] + ox, args[3] + oy);
        break;
      case 't':
        curveTo(args[0] + ox, args[1] + oy);
        break;
      case 'a':
        if (args[0] === 0 || args[1] === 0) lineTo(args[5] + ox, args[6] + oy);
        else curveTo(args[5] + ox, args[6] + oy);
        break;
    }
  }
  return { subpaths: subpaths.filter((s) => s.points.length > 1), curves };
}
