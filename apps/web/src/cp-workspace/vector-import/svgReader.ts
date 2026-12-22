/**
 * An SVG file as straight strokes in page coordinates.
 *
 * Read-only, as `lib/svgImage.ts` is: the text goes through `DOMParser`, which
 * runs no script, and the parsed document is walked and never inserted into the
 * page. Nothing is fetched: a `use` may point only at an element of the same
 * document, and an `@import` in a stylesheet is skipped. `DOMParser` exists only
 * on the main thread, so this reader does too.
 */
import {
  parseSvgLength,
  parseSvgViewBox,
  svgIntrinsicSize,
  type SvgViewBox,
} from '../../lib/svgImage';
import {
  applyMatrix,
  compose,
  IDENTITY,
  isFiniteMatrix,
  matrixScale,
  rotation,
  scaling,
  skewing,
  translation,
  type Matrix,
} from './affine';
import { parsePaint } from './svgColor';
import { parsePathData, type Subpath } from './svgPath';
import {
  computeStyle,
  parseStyleSheet,
  ROOT_STYLE,
  type ComputedStyle,
  type StyleRule,
} from './svgStyle';
import { thinFillLimit, thinRectangleAsLine } from './thinFill';
import { VectorImportError, type Point, type VectorPage, type VectorStroke } from './vectorTypes';

const SVG_NS = 'http://www.w3.org/2000/svg';
const XLINK_NS = 'http://www.w3.org/1999/xlink';
const MAX_USE_DEPTH = 16;

/** Elements whose content is drawn only when something refers to it, or never. */
const NOT_DRAWN: ReadonlySet<string> = new Set([
  'defs',
  'symbol',
  'clippath',
  'mask',
  'marker',
  'pattern',
  'style',
  'title',
  'desc',
  'metadata',
  'script',
  'lineargradient',
  'radialgradient',
  'filter',
  'text',
  'foreignobject',
]);

const UNIT_SCALE: Readonly<Record<string, number>> = {
  '': 1,
  px: 1,
  pt: 96 / 72,
  pc: 16,
  mm: 96 / 25.4,
  cm: 96 / 2.54,
  in: 96,
  q: 96 / 101.6,
  em: 16,
  rem: 16,
};

/** A coordinate or length in user units; null when it is not a number with a unit a file can resolve. */
function parseUserLength(value: string | null | undefined): number | null {
  if (value === null || value === undefined) return null;
  const match = /^([+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?)(px|pt|pc|mm|cm|in|q|r?em)?$/i.exec(
    value.trim()
  );
  if (!match) return null;
  const n = Number(match[1]) * UNIT_SCALE[(match[2] ?? '').toLowerCase()];
  return Number.isFinite(n) ? n : null;
}

function attrLength(el: Element, name: string): number {
  return parseUserLength(el.getAttribute(name)) ?? 0;
}

function parseTransform(value: string | null): Matrix {
  if (!value) return IDENTITY;
  let m: Matrix = IDENTITY;
  const call = /([a-zA-Z]+)\s*\(([^)]*)\)/g;
  let match: RegExpExecArray | null;
  while ((match = call.exec(value))) {
    const args = match[2]
      .split(/[\s,]+/)
      .filter(Boolean)
      .map(Number);
    if (args.some((n) => !Number.isFinite(n))) return IDENTITY;
    const [a = 0, b = 0, c = 0, d = 0, e = 0, f = 0] = args;
    let local: Matrix | null = null;
    switch (match[1]) {
      case 'matrix':
        if (args.length === 6) local = [a, b, c, d, e, f];
        break;
      case 'translate':
        local = translation(a, args.length > 1 ? b : 0);
        break;
      case 'scale':
        local = scaling(a, args.length > 1 ? b : a);
        break;
      case 'rotate':
        local =
          args.length === 3
            ? compose(translation(b, c), compose(rotation(a), translation(-b, -c)))
            : rotation(a);
        break;
      case 'skewX':
        local = skewing(a, 0);
        break;
      case 'skewY':
        local = skewing(0, a);
        break;
    }
    if (!local) return IDENTITY;
    m = compose(m, local);
  }
  return isFiniteMatrix(m) ? m : IDENTITY;
}

/** The matrix that fits `viewBox` into a `width` x `height` viewport as `preserveAspectRatio` says. */
function viewBoxMatrix(
  viewBox: SvgViewBox,
  width: number,
  height: number,
  par: string | null
): Matrix {
  const [align = 'xMidYMid', fit = 'meet'] = (par ?? '')
    .trim()
    .split(/\s+/)
    .filter((t) => t !== 'defer');
  if (align === 'none') {
    return compose(
      scaling(width / viewBox.width, height / viewBox.height),
      translation(-viewBox.x, -viewBox.y)
    );
  }
  const sx = width / viewBox.width;
  const sy = height / viewBox.height;
  const s = fit === 'slice' ? Math.max(sx, sy) : Math.min(sx, sy);
  const slackX = width - viewBox.width * s;
  const slackY = height - viewBox.height * s;
  const fx = align.includes('xMin') ? 0 : align.includes('xMax') ? 1 : 0.5;
  const fy = align.includes('YMin') ? 0 : align.includes('YMax') ? 1 : 0.5;
  return compose(
    translation(slackX * fx, slackY * fy),
    compose(scaling(s, s), translation(-viewBox.x, -viewBox.y))
  );
}

function parseDash(value: string, scale: number): number[] {
  if (value === 'none' || value.trim() === '') return [];
  const parts = value
    .split(/[\s,]+/)
    .filter(Boolean)
    .map(parseUserLength);
  if (parts.some((n) => n === null || n < 0)) return [];
  const numbers = parts as number[];
  if (numbers.length === 0 || numbers.every((n) => n === 0)) return [];
  const even = numbers.length % 2 === 0 ? numbers : [...numbers, ...numbers];
  return even.map((n) => n * scale);
}

function referenceOf(el: Element): string | null {
  const href = el.getAttribute('href') ?? el.getAttributeNS(XLINK_NS, 'href');
  return href && href.startsWith('#') ? href.slice(1) : null;
}

interface Walk {
  matrix: Matrix;
  style: ComputedStyle;
  depth: number;
}

class Reader {
  readonly strokes: VectorStroke[] = [];
  curves = 0;
  images = 0;
  private readonly byId = new Map<string, Element>();
  private readonly rules: StyleRule[] = [];
  private thinLimit = 2;

  constructor(private readonly doc: Document) {
    for (const el of Array.from(doc.querySelectorAll('[id]'))) {
      const id = el.getAttribute('id');
      if (id && !this.byId.has(id)) this.byId.set(id, el);
    }
    for (const style of Array.from(doc.getElementsByTagNameNS(SVG_NS, 'style'))) {
      const type = style.getAttribute('type');
      if (type && type !== 'text/css') continue;
      this.rules.push(...parseStyleSheet(style.textContent ?? '', this.rules.length));
    }
  }

  read(root: Element): VectorPage {
    const viewBox = parseSvgViewBox(root.getAttribute('viewBox'));
    const declaredW = parseSvgLength(root.getAttribute('width'));
    const declaredH = parseSvgLength(root.getAttribute('height'));
    const sized = viewBox !== null || declaredW !== null || declaredH !== null;
    const size = svgIntrinsicSize(declaredW, declaredH, viewBox);
    this.thinLimit = thinFillLimit(size.width, size.height);
    const matrix = viewBox
      ? viewBoxMatrix(viewBox, size.width, size.height, root.getAttribute('preserveAspectRatio'))
      : IDENTITY;
    const style = computeStyle(root, this.rules, ROOT_STYLE);
    if (style.display !== 'none') {
      this.children(root, {
        matrix: compose(matrix, parseTransform(root.getAttribute('transform'))),
        style,
        depth: 0,
      });
    }
    if (sized) return this.page(size.width, size.height);
    let width = 1;
    let height = 1;
    for (const s of this.strokes) {
      width = Math.max(width, s.a[0], s.b[0]);
      height = Math.max(height, s.a[1], s.b[1]);
    }
    return this.page(width, height);
  }

  private page(width: number, height: number): VectorPage {
    return { width, height, strokes: this.strokes, curves: this.curves, images: this.images };
  }

  private children(parent: Element, walk: Walk): void {
    for (const child of Array.from(parent.children)) this.visit(child, walk);
  }

  private visit(el: Element, parent: Walk, referenced = false): void {
    if (el.namespaceURI !== SVG_NS) return;
    const tag = el.localName.toLowerCase();
    if (NOT_DRAWN.has(tag) && !(referenced && tag === 'symbol')) return;
    const style = computeStyle(el, this.rules, parent.style);
    if (style.display === 'none' || Number.parseFloat(style.opacity) === 0) return;
    const matrix = compose(parent.matrix, parseTransform(el.getAttribute('transform')));
    const walk: Walk = { matrix, style, depth: parent.depth };
    switch (tag) {
      case 'g':
      case 'a':
      case 'switch':
        this.children(el, walk);
        break;
      case 'svg':
      case 'symbol':
        this.nested(el, walk);
        break;
      case 'use':
        this.use(el, walk);
        break;
      case 'image':
        if (style.visibility === 'visible') this.images++;
        break;
      case 'line':
        this.shape(
          walk,
          [
            {
              points: [
                [attrLength(el, 'x1'), attrLength(el, 'y1')],
                [attrLength(el, 'x2'), attrLength(el, 'y2')],
              ],
              closed: false,
            },
          ],
          false
        );
        break;
      case 'polyline':
      case 'polygon': {
        const numbers = (el.getAttribute('points') ?? '')
          .split(/[\s,]+/)
          .filter(Boolean)
          .map(Number);
        const points: Point[] = [];
        for (let i = 0; i + 1 < numbers.length; i += 2) points.push([numbers[i], numbers[i + 1]]);
        if (points.length > 1 && numbers.every(Number.isFinite)) {
          this.shape(walk, [{ points, closed: tag === 'polygon' }], true);
        }
        break;
      }
      case 'rect':
        this.rect(el, walk);
        break;
      case 'circle':
      case 'ellipse':
        this.curves++;
        break;
      case 'path': {
        const parsed = parsePathData(el.getAttribute('d') ?? '');
        this.curves += parsed.curves;
        this.shape(walk, parsed.subpaths, true);
        break;
      }
    }
  }

  private nested(el: Element, walk: Walk): void {
    const x = attrLength(el, 'x');
    const y = attrLength(el, 'y');
    const viewBox = parseSvgViewBox(el.getAttribute('viewBox'));
    const width = parseSvgLength(el.getAttribute('width'));
    const height = parseSvgLength(el.getAttribute('height'));
    let inner = compose(walk.matrix, translation(x, y));
    if (viewBox && width !== null && height !== null) {
      inner = compose(
        inner,
        viewBoxMatrix(viewBox, width, height, el.getAttribute('preserveAspectRatio'))
      );
    }
    this.children(el, { ...walk, matrix: inner });
  }

  private use(el: Element, walk: Walk): void {
    const id = referenceOf(el);
    const target = id === null ? undefined : this.byId.get(id);
    if (!target || walk.depth >= MAX_USE_DEPTH || target.contains(el)) return;
    const at = compose(walk.matrix, translation(attrLength(el, 'x'), attrLength(el, 'y')));
    this.visit(target, { ...walk, matrix: at, depth: walk.depth + 1 }, true);
  }

  private rect(el: Element, walk: Walk): void {
    const x = attrLength(el, 'x');
    const y = attrLength(el, 'y');
    const w = attrLength(el, 'width');
    const h = attrLength(el, 'height');
    if (w <= 0 || h <= 0) return;
    if (attrLength(el, 'rx') > 0 || attrLength(el, 'ry') > 0) {
      this.curves++;
      return;
    }
    this.shape(
      walk,
      [
        {
          points: [
            [x, y],
            [x + w, y],
            [x + w, y + h],
            [x, y + h],
          ],
          closed: true,
        },
      ],
      true
    );
  }

  private shape(walk: Walk, subpaths: readonly Subpath[], fillable: boolean): void {
    const { style, matrix } = walk;
    if (style.visibility !== 'visible') return;
    const currentColor = parsePaint(style.color, '#000000')?.hex ?? '#000000';
    const stroke = parsePaint(style.stroke, currentColor);
    const strokeWidth = parseUserLength(style['stroke-width']) ?? 1;
    const strokeOpacity = Number.parseFloat(style['stroke-opacity']);
    const scale = matrixScale(matrix);
    const stroked = stroke !== null && strokeWidth > 0 && !(strokeOpacity === 0);
    if (stroked) {
      const width = strokeWidth * scale;
      const dash = parseDash(style['stroke-dasharray'], scale);
      for (const sub of subpaths) {
        const pts = sub.points.map((p) => applyMatrix(matrix, p));
        const last = sub.closed ? pts.length : pts.length - 1;
        for (let i = 0; i < last; i++) {
          this.push(pts[i], pts[(i + 1) % pts.length], stroke.hex, width, dash, false);
        }
      }
      return;
    }
    if (!fillable) return;
    const fill = parsePaint(style.fill, currentColor);
    if (fill === null || Number.parseFloat(style['fill-opacity']) === 0) return;
    for (const sub of subpaths) {
      if (!sub.closed && !(sub.points.length === 5)) continue;
      const thin = thinRectangleAsLine(
        sub.points.map((p) => applyMatrix(matrix, p)),
        this.thinLimit
      );
      if (thin) this.push(thin.a, thin.b, fill.hex, thin.width, [], true);
    }
  }

  private push(
    a: Point,
    b: Point,
    color: string | null,
    width: number,
    dash: number[],
    fromFill: boolean
  ): void {
    if (!(Math.hypot(b[0] - a[0], b[1] - a[1]) > 0)) return;
    this.strokes.push({ a, b, color, width, dash, order: this.strokes.length, fromFill });
  }
}

/** Read the straight lines of an SVG file. Throws a `VectorImportError` for text that is not an SVG document. */
export function readSvgVector(text: string): VectorPage {
  const doc = new DOMParser().parseFromString(text, 'image/svg+xml');
  const root = doc.documentElement;
  if (
    !root ||
    root.namespaceURI !== SVG_NS ||
    root.localName !== 'svg' ||
    doc.getElementsByTagName('parsererror').length > 0
  ) {
    throw new VectorImportError('not-svg', 'The file is not an SVG document');
  }
  return new Reader(doc).read(root);
}
