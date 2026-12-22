import { describe, expect, it } from 'vitest';
import pkg from '../../../package.json';
import { PDF_OPS, pageFromOperators, type PdfOperatorList } from './pdfOperators';
import { startPdfjs } from './pdfjsHost';
import { fixtureBytes } from './testSupport';
import type { Matrix } from './affine';

const { pdfjs } = startPdfjs();

async function operatorList(name: string) {
  const task = pdfjs.getDocument({ data: fixtureBytes(name), verbosity: 0, useSystemFonts: false });
  const doc = await task.promise;
  const page = await doc.getPage(1);
  const list = await page.getOperatorList({ annotationMode: 0 });
  await task.destroy();
  return list;
}

type Entry = [number, unknown];
const ops = (...entries: Entry[]): PdfOperatorList => ({
  fnArray: entries.map(([fn]) => fn),
  argsArray: entries.map(([, args]) => args),
});
const path = (drawOp: number, ...buffer: number[]): Entry => [
  PDF_OPS.constructPath,
  [drawOp, [Float32Array.from(buffer)], Float32Array.of(0, 0, 1, 1)],
];
const geometry = { width: 100, height: 100, transform: [1, 0, 0, 1, 0, 0] as Matrix };
const read = (list: PdfOperatorList, visible?: (group: unknown) => boolean) =>
  pageFromOperators(list, geometry, visible);

describe('the pinned pdfjs-dist', () => {
  it('is installed at exactly the version package.json pins, with no range', () => {
    expect(pkg.dependencies['pdfjs-dist']).toMatch(/^\d+\.\d+\.\d+$/);
    expect(pdfjs.version).toBe(pkg.dependencies['pdfjs-dist']);
  });

  it('numbers every operator this adapter reads as it expects', () => {
    for (const [name, value] of Object.entries(PDF_OPS)) {
      expect(pdfjs.OPS[name as keyof typeof pdfjs.OPS], name).toBe(value);
    }
  });

  it('writes constructPath as [drawOp, [Float32Array | null], minMax | null]', async () => {
    const list = await operatorList('no-pattern.pdf');
    const constructs = Array.from(list.fnArray).flatMap((fn, i) =>
      fn === pdfjs.OPS.constructPath ? [list.argsArray[i]] : []
    );
    expect(constructs.length).toBeGreaterThan(3);
    for (const args of constructs as [number, (Float32Array | null)[], Float32Array | null][]) {
      expect(args).toHaveLength(3);
      expect(typeof args[0]).toBe('number');
      expect(args[1]).toHaveLength(1);
      if (args[1][0] === null) {
        expect(args[2]).toBeNull();
        expect(args[0]).toBe(pdfjs.OPS.endPath);
      } else {
        expect(args[1][0]).toBeInstanceOf(Float32Array);
        expect(args[2]).toBeInstanceOf(Float32Array);
        expect(args[2]).toHaveLength(4);
      }
    }
    const buffers = constructs
      .map((c) => (c as [number, (Float32Array | null)[]])[1][0])
      .filter((b): b is Float32Array => b !== null);
    expect(
      buffers.some((b) => Array.from(b).join() === '0,72,200,1,272,200,1,272,320,1,72,320,4')
    ).toBe(true);
    expect(buffers.some((b) => b[0] === 0 && b.length > 6 && b.includes(2))).toBe(true);
    expect(constructs.some((c) => (c as [number, (Float32Array | null)[]])[1][0] === null)).toBe(
      true
    );
  });

  it('turns every colour space into a hex string through setStrokeRGBColor', async () => {
    const rgb = await operatorList('kabuto-rgb.pdf');
    const cmyk = await operatorList('kabuto-form-cmyk-rotated.pdf');
    const colours = (list: Awaited<ReturnType<typeof operatorList>>) =>
      Array.from(list.fnArray).flatMap((fn, i) =>
        fn === pdfjs.OPS.setStrokeRGBColor ? [list.argsArray[i]] : []
      );
    expect(new Set(colours(rgb).map((c) => (c as string[])[0]))).toEqual(
      new Set(['#000000', '#0000ff', '#ff0000', '#808080'])
    );
    for (const c of colours(cmyk)) expect((c as string[])[0]).toMatch(/^#[0-9a-f]{6}$/);
    expect(colours(cmyk)).toHaveLength(3);
    expect(Array.from(cmyk.fnArray)).not.toContain(pdfjs.OPS.setStrokeCMYKColor);
    expect(Array.from(rgb.fnArray)).not.toContain(pdfjs.OPS.setStrokeGray);
  });

  it('inlines a form object between paintFormXObjectBegin and End, with its matrix', async () => {
    const list = await operatorList('kabuto-form-cmyk-rotated.pdf');
    const at = Array.from(list.fnArray).indexOf(pdfjs.OPS.paintFormXObjectBegin);
    expect(at).toBeGreaterThanOrEqual(0);
    const [matrix, bbox] = list.argsArray[at] as [ArrayLike<number>, ArrayLike<number>];
    expect(Array.from(matrix).map((n) => Math.round(n * 100) / 100)).toEqual([
      0.8, 0, 0, 0.8, 40, 60,
    ]);
    expect(Array.from(bbox)).toEqual([0, 0, 400, 400]);
    expect(Array.from(list.fnArray)).toContain(pdfjs.OPS.paintFormXObjectEnd);
    expect(
      Array.from(list.fnArray)
        .slice(at)
        .filter((fn) => fn === pdfjs.OPS.constructPath).length
    ).toBeGreaterThan(30);
  });
});

describe('pageFromOperators', () => {
  it('strokes a line with the current colour, width and dash', () => {
    const page = read(
      ops(
        [PDF_OPS.setStrokeRGBColor, ['#FF0000']],
        [PDF_OPS.setLineWidth, [2]],
        [PDF_OPS.setDash, [[3, 1], 0]],
        path(PDF_OPS.stroke, 0, 5, 5, 1, 15, 5)
      )
    );
    expect(page.strokes).toEqual([
      {
        a: [5, 5],
        b: [15, 5],
        color: '#ff0000',
        width: 2,
        dash: [3, 1],
        order: 0,
        fromFill: false,
      },
    ]);
  });

  it('starts black with a width of one and no dash', () => {
    expect(read(ops(path(PDF_OPS.stroke, 0, 0, 0, 1, 1, 1))).strokes[0]).toMatchObject({
      color: '#000000',
      width: 1,
      dash: [],
    });
  });

  it('applies the page transform, scales width and dash with the matrix in force, and drops both on restore', () => {
    const page = pageFromOperators(
      ops(
        [PDF_OPS.save, []],
        [PDF_OPS.transform, [2, 0, 0, 2, 10, 0]],
        [PDF_OPS.setLineWidth, [1.5]],
        [PDF_OPS.setDash, [[2, 1], 0]],
        path(PDF_OPS.stroke, 0, 1, 1, 1, 5, 1),
        [PDF_OPS.restore, []],
        path(PDF_OPS.stroke, 0, 1, 1, 1, 5, 1)
      ),
      { width: 100, height: 100, transform: [1, 0, 0, -1, 0, 100] }
    );
    expect(page.strokes[0]).toMatchObject({ a: [12, 98], b: [20, 98], width: 3, dash: [4, 2] });
    expect(page.strokes[1]).toMatchObject({ a: [1, 99], b: [5, 99], width: 1, dash: [] });
  });

  it('puts a colour back on restore', () => {
    const page = read(
      ops(
        [PDF_OPS.save, []],
        [PDF_OPS.setStrokeRGBColor, ['#00ff00']],
        [PDF_OPS.restore, []],
        path(PDF_OPS.stroke, 0, 0, 0, 1, 9, 0)
      )
    );
    expect(page.strokes[0].color).toBe('#000000');
  });

  it('applies a form object matrix until its end', () => {
    const page = read(
      ops(
        [
          PDF_OPS.paintFormXObjectBegin,
          [
            [1, 0, 0, 1, 7, 7],
            [0, 0, 50, 50],
          ],
        ],
        path(PDF_OPS.stroke, 0, 0, 0, 1, 10, 0),
        [PDF_OPS.paintFormXObjectEnd, []],
        path(PDF_OPS.stroke, 0, 0, 0, 1, 10, 0)
      )
    );
    expect(page.strokes.map((s) => s.a)).toEqual([
      [7, 7],
      [0, 0],
    ]);
  });

  it('reads width and dash from a graphics state', () => {
    const page = read(
      ops(
        [
          PDF_OPS.setGState,
          [
            [
              ['LW', 4],
              ['D', [[5, 5], 0]],
              ['CA', 0.5],
            ],
          ],
        ],
        path(PDF_OPS.stroke, 0, 0, 0, 1, 10, 0)
      )
    );
    expect(page.strokes[0]).toMatchObject({ width: 4, dash: [5, 5] });
  });

  it('closes a path, and draws a two-point closed path once', () => {
    const triangle = read(ops(path(PDF_OPS.closeStroke, 0, 0, 0, 1, 10, 0, 1, 10, 10, 4)));
    expect(triangle.strokes.map((s) => [...s.a, ...s.b])).toEqual([
      [0, 0, 10, 0],
      [10, 0, 10, 10],
      [10, 10, 0, 0],
    ]);
    const flat = read(ops(path(PDF_OPS.stroke, 0, 0, 0, 1, 10, 10, 4)));
    expect(flat.strokes).toHaveLength(1);
  });

  it('counts curves, draws no chord across them, and carries on from where they end', () => {
    const page = read(
      ops(
        path(PDF_OPS.stroke, 0, 0, 0, 1, 10, 0, 2, 10, 5, 15, 5, 20, 0, 1, 30, 0, 3, 35, 5, 40, 0)
      )
    );
    expect(page.curves).toBe(2);
    expect(page.strokes.map((s) => [...s.a, ...s.b])).toEqual([
      [0, 0, 10, 0],
      [20, 0, 30, 0],
    ]);
  });

  it('reads a filled thin rectangle as a line, and nothing else that is filled', () => {
    const thin = read(
      ops(
        [PDF_OPS.setFillRGBColor, ['#0000ff']],
        path(PDF_OPS.fill, 0, 10, 10, 1, 60, 10, 1, 60, 10.8, 1, 10, 10.8, 4)
      )
    );
    expect(thin.strokes).toHaveLength(1);
    expect(thin.strokes[0]).toMatchObject({ color: '#0000ff', fromFill: true, dash: [] });
    expect(thin.strokes[0].width).toBeCloseTo(0.8);
    expect(thin.strokes[0].a[0]).toBeCloseTo(10);
    expect(thin.strokes[0].b[0]).toBeCloseTo(60);
    const fat = read(ops(path(PDF_OPS.fill, 0, 10, 10, 1, 60, 10, 1, 60, 40, 1, 10, 40, 4)));
    expect(fat.strokes).toEqual([]);
  });

  it('reads a rectangle that is both filled and stroked as its stroke', () => {
    const page = read(
      ops(path(PDF_OPS.fillStroke, 0, 10, 10, 1, 60, 10, 1, 60, 10.8, 1, 10, 10.8, 4))
    );
    expect(page.strokes).toHaveLength(4);
    expect(page.strokes.every((s) => !s.fromFill)).toBe(true);
  });

  it('draws nothing for a path that ends without painting, or an empty one', () => {
    expect(read(ops(path(PDF_OPS.endPath, 0, 0, 0, 1, 9, 9))).strokes).toEqual([]);
    expect(read(ops([PDF_OPS.constructPath, [PDF_OPS.endPath, [null], null]])).strokes).toEqual([]);
  });

  it('leaves the colour unknown for a pattern or a transparent paint', () => {
    const page = read(
      ops(
        [PDF_OPS.setStrokeColorN, [['TilingPattern', 'p1']]],
        path(PDF_OPS.stroke, 0, 0, 0, 1, 9, 0),
        [PDF_OPS.setStrokeRGBColor, ['#123456']],
        [PDF_OPS.setStrokeTransparent, []],
        path(PDF_OPS.stroke, 0, 0, 1, 1, 9, 1)
      )
    );
    expect(page.strokes.map((s) => s.color)).toEqual([null, null]);
  });

  it('skips content on a hidden layer, counts what it skips, and resumes after it', () => {
    const hidden = { type: 'OCG', id: 'off' };
    const page = read(
      ops(
        [PDF_OPS.beginMarkedContentProps, ['OC', hidden]],
        path(PDF_OPS.stroke, 0, 0, 0, 1, 9, 0),
        [PDF_OPS.beginMarkedContent, ['Span']],
        path(PDF_OPS.stroke, 0, 0, 1, 1, 9, 1),
        [PDF_OPS.paintImageXObject, ['img', 4, 4]],
        [PDF_OPS.endMarkedContent, []],
        [PDF_OPS.endMarkedContent, []],
        path(PDF_OPS.stroke, 0, 0, 2, 1, 9, 2),
        [PDF_OPS.paintImageXObject, ['img', 4, 4]]
      ),
      (group) => group !== hidden
    );
    expect(page.strokes.map((s) => s.a[1])).toEqual([2]);
    expect(page.images).toBe(1);
  });

  it('counts every kind of image', () => {
    const page = read(
      ops(
        [PDF_OPS.paintImageXObject, ['a', 1, 1]],
        [PDF_OPS.paintInlineImageXObject, [{}]],
        [PDF_OPS.paintImageMaskXObject, [{}]],
        [PDF_OPS.paintImageXObjectRepeat, ['a', 1, 1, 0, 0, 1, 1]]
      )
    );
    expect(page.images).toBe(4);
  });

  it('numbers strokes in the order they were painted', () => {
    const page = read(
      ops(
        path(PDF_OPS.stroke, 0, 0, 0, 1, 9, 0, 0, 0, 5, 1, 9, 5),
        path(PDF_OPS.stroke, 0, 0, 9, 1, 9, 9)
      )
    );
    expect(page.strokes.map((s) => s.order)).toEqual([0, 1, 2]);
  });
});
