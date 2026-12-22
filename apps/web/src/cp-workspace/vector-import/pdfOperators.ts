/**
 * The one place that knows how pdfjs-dist writes a page as an operator list.
 * Everything else sees `VectorPage`.
 *
 * Written against pdfjs-dist 6.5.438 (pinned exactly in `apps/web/package.json`).
 * The format is internal, so what this file relies on, read from that version's
 * `pdf.worker.mjs` and checked by `pdfOperators.test.ts` against real PDFs:
 *
 * - `OPS.constructPath` has the arguments `[drawOp, [Float32Array | null], minMax | null]`.
 *   `drawOp` is the painting operator that ended the path (stroke, fill, ...), and
 *   the array holds one flat buffer of `DrawOPS` codes with their coordinates:
 *   `0 x y` move, `1 x y` line, `2 x1 y1 x2 y2 x y` cubic, `3 x1 y1 x y` quadratic,
 *   `4` close. An empty path is `[drawOp, [null], null]`. `re` arrives as a move,
 *   three lines and a close, and a zero-width one as a move, a line and a close.
 * - Every stroke and fill colour arrives as `setStrokeRGBColor` / `setFillRGBColor`
 *   with one `#rrggbb` string, whatever space the file used (grey, CMYK, ICC).
 * - `paintFormXObjectBegin` has `[matrix | null, bbox | null]`, and its form's
 *   operators follow inline up to `paintFormXObjectEnd`.
 * - `setGState` has `[[key, value], ...]`, and `LW` and `D` carry a width and a dash.
 *
 * To move the pin: change the version, run `pdfOperators.test.ts`, and fix this
 * file until it passes. The tests name which assumption broke; nothing outside
 * this file reads an operator list.
 */
import { applyMatrix, compose, matrixScale, type Matrix } from './affine';
import { thinFillLimit, thinRectangleAsLine } from './thinFill';
import type { Point, VectorPage, VectorStroke } from './vectorTypes';

/** The pdfjs `OPS` this adapter reads. The test compares each to the installed `OPS`. */
export const PDF_OPS = {
  setLineWidth: 2,
  setDash: 6,
  setGState: 9,
  save: 10,
  restore: 11,
  transform: 12,
  stroke: 20,
  closeStroke: 21,
  fill: 22,
  eoFill: 23,
  fillStroke: 24,
  eoFillStroke: 25,
  closeFillStroke: 26,
  closeEOFillStroke: 27,
  endPath: 28,
  setStrokeColorN: 53,
  setFillColorN: 55,
  setStrokeRGBColor: 58,
  setFillRGBColor: 59,
  beginMarkedContent: 69,
  beginMarkedContentProps: 70,
  endMarkedContent: 71,
  paintFormXObjectBegin: 74,
  paintFormXObjectEnd: 75,
  paintImageMaskXObject: 83,
  paintImageMaskXObjectGroup: 84,
  paintImageXObject: 85,
  paintInlineImageXObject: 86,
  paintInlineImageXObjectGroup: 87,
  paintImageXObjectRepeat: 88,
  paintImageMaskXObjectRepeat: 89,
  constructPath: 91,
  setStrokeTransparent: 92,
  setFillTransparent: 93,
} as const;

/** `DrawOPS` in the buffer of a `constructPath`. */
const DRAW = { move: 0, line: 1, cubic: 2, quadratic: 3, close: 4 } as const;

const IMAGE_OPS: ReadonlySet<number> = new Set([
  PDF_OPS.paintImageMaskXObject,
  PDF_OPS.paintImageMaskXObjectGroup,
  PDF_OPS.paintImageXObject,
  PDF_OPS.paintInlineImageXObject,
  PDF_OPS.paintInlineImageXObjectGroup,
  PDF_OPS.paintImageXObjectRepeat,
  PDF_OPS.paintImageMaskXObjectRepeat,
]);

const STROKE_ENDS: ReadonlySet<number> = new Set([
  PDF_OPS.stroke,
  PDF_OPS.closeStroke,
  PDF_OPS.fillStroke,
  PDF_OPS.eoFillStroke,
  PDF_OPS.closeFillStroke,
  PDF_OPS.closeEOFillStroke,
]);

const FILL_ENDS: ReadonlySet<number> = new Set([PDF_OPS.fill, PDF_OPS.eoFill]);

/** What `page.getOperatorList()` resolves to, as far as this file reads it. */
export interface PdfOperatorList {
  fnArray: ArrayLike<number>;
  argsArray: ArrayLike<unknown>;
}

export interface PdfPageGeometry {
  width: number;
  height: number;
  /** User space to page coordinates (y down), which pdfjs's viewport gives. */
  transform: Matrix;
}

interface Graphics {
  ctm: Matrix;
  strokeColor: string | null;
  fillColor: string | null;
  lineWidth: number;
  dash: number[];
}

interface Subpath {
  points: Point[];
  closed: boolean;
}

function colorOf(args: unknown): string | null {
  const value = Array.isArray(args) ? args[0] : undefined;
  return typeof value === 'string' && /^#[0-9a-fA-F]{6}$/.test(value) ? value.toLowerCase() : null;
}

function dashOf(array: unknown): number[] {
  if (!Array.isArray(array)) return [];
  const numbers = array.filter((n): n is number => typeof n === 'number' && n >= 0);
  if (numbers.length === 0 || numbers.every((n) => n === 0)) return [];
  return numbers.length % 2 === 0 ? numbers : [...numbers, ...numbers];
}

/** The straight subpaths of one `constructPath` buffer, and how many curves it held. */
function subpathsOf(buffer: ArrayLike<number>): { subpaths: Subpath[]; curves: number } {
  const subpaths: Subpath[] = [];
  let curves = 0;
  let open: Subpath | null = null;
  let start: Point = [0, 0];
  let at: Point = [0, 0];
  const begin = (p: Point) => {
    open = { points: [p], closed: false };
    subpaths.push(open);
    at = p;
  };
  for (let i = 0; i < buffer.length;) {
    switch (buffer[i++]) {
      case DRAW.move:
        start = [buffer[i], buffer[i + 1]];
        i += 2;
        begin(start);
        break;
      case DRAW.line: {
        const p: Point = [buffer[i], buffer[i + 1]];
        i += 2;
        if (!open) begin(at);
        (open as Subpath | null)?.points.push(p);
        at = p;
        break;
      }
      case DRAW.cubic:
        curves++;
        begin([buffer[i + 4], buffer[i + 5]]);
        i += 6;
        break;
      case DRAW.quadratic:
        curves++;
        begin([buffer[i + 2], buffer[i + 3]]);
        i += 4;
        break;
      case DRAW.close:
        if (open) {
          const sub: Subpath = open;
          if (sub.points.length > 2) sub.closed = true;
        }
        open = null;
        at = start;
        break;
      default:
        return { subpaths: subpaths.filter((s) => s.points.length > 1), curves };
    }
  }
  return { subpaths: subpaths.filter((s) => s.points.length > 1), curves };
}

/**
 * Read a page's straight strokes. `isVisible` answers for an optional-content
 * group (a PDF layer) so content on a layer that is switched off is skipped;
 * without it every layer counts.
 */
export function pageFromOperators(
  list: PdfOperatorList,
  geometry: PdfPageGeometry,
  isVisible: (group: unknown) => boolean = () => true
): VectorPage {
  const strokes: VectorStroke[] = [];
  let curves = 0;
  let images = 0;
  const thinLimit = thinFillLimit(geometry.width, geometry.height);
  let gs: Graphics = {
    ctm: geometry.transform,
    strokeColor: '#000000',
    fillColor: '#000000',
    lineWidth: 1,
    dash: [],
  };
  const stack: Graphics[] = [];
  const content: boolean[] = [];
  const visible = () => content.every(Boolean);

  const push = (
    a: Point,
    b: Point,
    color: string | null,
    width: number,
    dash: number[],
    fromFill: boolean
  ) => {
    if (!(Math.hypot(b[0] - a[0], b[1] - a[1]) > 0)) return;
    strokes.push({ a, b, color, width, dash, order: strokes.length, fromFill });
  };

  const paint = (drawOp: number, buffer: ArrayLike<number>) => {
    const built = subpathsOf(buffer);
    curves += built.curves;
    if (!visible()) return;
    const toPage = (p: Point) => applyMatrix(gs.ctm, p);
    if (STROKE_ENDS.has(drawOp)) {
      const scale = matrixScale(gs.ctm);
      const width = gs.lineWidth * scale;
      const dash = gs.dash.map((n) => n * scale);
      for (const sub of built.subpaths) {
        const pts = sub.points.map(toPage);
        const last = sub.closed ? pts.length : pts.length - 1;
        for (let i = 0; i < last; i++)
          push(pts[i], pts[(i + 1) % pts.length], gs.strokeColor, width, dash, false);
      }
    } else if (FILL_ENDS.has(drawOp)) {
      for (const sub of built.subpaths) {
        const thin = thinRectangleAsLine(sub.points.map(toPage), thinLimit);
        if (thin) push(thin.a, thin.b, gs.fillColor, thin.width, [], true);
      }
    }
  };

  const { fnArray, argsArray } = list;
  for (let k = 0; k < fnArray.length; k++) {
    const fn = fnArray[k];
    const args = argsArray[k];
    switch (fn) {
      case PDF_OPS.save:
        stack.push(gs);
        break;
      case PDF_OPS.restore:
        gs = stack.pop() ?? gs;
        break;
      case PDF_OPS.transform:
        if (Array.isArray(args) && args.length === 6)
          gs = { ...gs, ctm: compose(gs.ctm, args as unknown as Matrix) };
        break;
      case PDF_OPS.paintFormXObjectBegin: {
        stack.push(gs);
        const matrix = Array.isArray(args) ? args[0] : null;
        if (matrix && matrix.length === 6)
          gs = { ...gs, ctm: compose(gs.ctm, Array.from(matrix) as unknown as Matrix) };
        break;
      }
      case PDF_OPS.paintFormXObjectEnd:
        gs = stack.pop() ?? gs;
        break;
      case PDF_OPS.setLineWidth:
        if (Array.isArray(args) && typeof args[0] === 'number') gs = { ...gs, lineWidth: args[0] };
        break;
      case PDF_OPS.setDash:
        if (Array.isArray(args)) gs = { ...gs, dash: dashOf(args[0]) };
        break;
      case PDF_OPS.setGState:
        if (Array.isArray(args) && Array.isArray(args[0])) {
          for (const [key, value] of args[0] as [string, unknown][]) {
            if (key === 'LW' && typeof value === 'number') gs = { ...gs, lineWidth: value };
            else if (key === 'D' && Array.isArray(value)) gs = { ...gs, dash: dashOf(value[0]) };
          }
        }
        break;
      case PDF_OPS.setStrokeRGBColor:
        gs = { ...gs, strokeColor: colorOf(args) };
        break;
      case PDF_OPS.setFillRGBColor:
        gs = { ...gs, fillColor: colorOf(args) };
        break;
      case PDF_OPS.setStrokeColorN:
      case PDF_OPS.setStrokeTransparent:
        gs = { ...gs, strokeColor: null };
        break;
      case PDF_OPS.setFillColorN:
      case PDF_OPS.setFillTransparent:
        gs = { ...gs, fillColor: null };
        break;
      case PDF_OPS.beginMarkedContent:
        content.push(true);
        break;
      case PDF_OPS.beginMarkedContentProps:
        content.push(Array.isArray(args) && args[0] === 'OC' ? isVisible(args[1]) : true);
        break;
      case PDF_OPS.endMarkedContent:
        content.pop();
        break;
      case PDF_OPS.constructPath:
        if (Array.isArray(args)) {
          const [drawOp, data] = args as [number, (ArrayLike<number> | null)[] | undefined];
          paint(drawOp, data?.[0] ?? []);
        }
        break;
      default:
        if (IMAGE_OPS.has(fn) && visible()) images++;
    }
  }
  return { width: geometry.width, height: geometry.height, strokes, curves, images };
}
