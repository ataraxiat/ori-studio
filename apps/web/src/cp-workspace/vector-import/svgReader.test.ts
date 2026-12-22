// @vitest-environment jsdom
import { describe, expect, it } from 'vitest';
import { readSvgVector } from './svgReader';
import { VectorImportError } from './vectorTypes';

const svg = (body: string, attrs = 'width="100" height="100" viewBox="0 0 100 100"') =>
  `<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" ${attrs}>${body}</svg>`;

const read = (body: string, attrs?: string) => readSvgVector(svg(body, attrs));
const ends = (body: string, attrs?: string) =>
  read(body, attrs).strokes.map((s) => [...s.a, ...s.b].map((n) => Math.round(n * 1000) / 1000));

describe('shapes', () => {
  it('reads a line with its stroke, width and source order', () => {
    const page = read(
      '<line x1="1" y1="2" x2="31" y2="42" stroke="#ff0000" stroke-width="3"/><line x2="5" y2="5" stroke="blue"/>'
    );
    expect(page.strokes).toMatchObject([
      { a: [1, 2], b: [31, 42], color: '#ff0000', width: 3, dash: [], order: 0, fromFill: false },
      { a: [0, 0], b: [5, 5], color: '#0000ff', width: 1, order: 1 },
    ]);
    expect(page).toMatchObject({ width: 100, height: 100, curves: 0, images: 0 });
  });

  it('reads polylines open, polygons closed, and rects as four edges', () => {
    expect(ends('<polyline points="0,0 10,0 10,10" stroke="#000"/>')).toEqual([
      [0, 0, 10, 0],
      [10, 0, 10, 10],
    ]);
    expect(ends('<polygon points="0,0 10,0 10,10" stroke="#000"/>')).toEqual([
      [0, 0, 10, 0],
      [10, 0, 10, 10],
      [10, 10, 0, 0],
    ]);
    expect(ends('<rect x="5" y="6" width="10" height="20" stroke="#000"/>')).toEqual([
      [5, 6, 15, 6],
      [15, 6, 15, 26],
      [15, 26, 5, 26],
      [5, 26, 5, 6],
    ]);
  });

  it('reads the straight parts of a path, absolute and relative, and counts the curves it skips', () => {
    expect(ends('<path d="M10 10 H30 V30 h-20 z m5 5 l10 0" stroke="#000"/>')).toEqual([
      [10, 10, 30, 10],
      [30, 10, 30, 30],
      [30, 30, 10, 30],
      [10, 30, 10, 10],
      [15, 15, 25, 15],
    ]);
    const page = read(
      '<path d="M0 0 L10 0 C10 5 15 5 15 10 L30 10 Q20 20 0 10 Z M50 50 A5 5 0 0 1 60 50 T70 70" stroke="#000"/><circle r="4" stroke="#000"/>'
    );
    expect(page.curves).toBe(5);
    expect(page.strokes.map((s) => [...s.a, ...s.b])).toEqual([
      [0, 0, 10, 0],
      [15, 10, 30, 10],
      [0, 10, 0, 0],
    ]);
  });

  it('reads compact path numbers and arc flags', () => {
    expect(ends('<path d="M10-5.5.5.5l-1e1,0" stroke="#000"/>')).toEqual([
      [10, -5.5, 0.5, 0.5],
      [0.5, 0.5, -9.5, 0.5],
    ]);
    expect(read('<path d="M0 0a1 1 0 011 1" stroke="#000"/>').curves).toBe(1);
  });

  it('treats an arc with a zero radius as the straight line it is', () => {
    expect(ends('<path d="M0 0 A0 5 0 0 1 10 10" stroke="#000"/>')).toEqual([[0, 0, 10, 10]]);
  });

  it('counts a circle, an ellipse and a rounded rect as curves and draws none of them', () => {
    const page = read(
      '<circle r="4" stroke="#000"/><ellipse rx="2" ry="3" stroke="#000"/><rect width="10" height="10" rx="2" stroke="#000"/>'
    );
    expect(page.curves).toBe(3);
    expect(page.strokes).toEqual([]);
  });

  it('counts images, and not ones that are not drawn', () => {
    const page = read(
      '<image href="data:image/png;base64,AAAA" width="5" height="5"/><defs><image id="x" href="data:,x"/></defs><image display="none" href="data:,y"/>'
    );
    expect(page.images).toBe(1);
  });
});

describe('transforms', () => {
  const line = '<line x2="10" stroke="#000"/>';
  it.each([
    ['matrix(0 1 -1 0 5 5)', [5, 5, 5, 15]],
    ['translate(3 4)', [3, 4, 13, 4]],
    ['translate(3)', [3, 0, 13, 0]],
    ['scale(2 3)', [0, 0, 20, 0]],
    ['scale(2)', [0, 0, 20, 0]],
    ['rotate(90)', [0, 0, 0, 10]],
    ['rotate(90 10 0)', [10, -10, 10, 0]],
    ['skewX(45)', [0, 0, 10, 0]],
    ['skewY(45)', [0, 0, 10, 10]],
    ['translate(10 0) rotate(90) scale(0.5)', [10, 0, 10, 5]],
  ])('%s', (transform, expected) => {
    expect(ends(`<g transform="${transform}">${line}</g>`)).toEqual([expected]);
  });

  it('skewX moves the far end of a vertical line', () => {
    expect(ends('<g transform="skewX(45)"><line y2="10" stroke="#000"/></g>')).toEqual([
      [0, 0, 10, 10],
    ]);
  });

  it('nests, and scales the width and the dash with the transform', () => {
    const page = read(
      '<g transform="translate(5 5)"><g transform="scale(2)"><line x2="10" stroke="#000" stroke-width="2" stroke-dasharray="3 1"/></g></g>'
    );
    expect(page.strokes[0]).toMatchObject({ a: [5, 5], b: [25, 5], width: 4, dash: [6, 2] });
  });

  it('repeats an odd dash list and drops one that is not a list of lengths', () => {
    const dash = (value: string) =>
      read(`<line x2="9" stroke="#000" stroke-dasharray="${value}"/>`).strokes[0].dash;
    expect(dash('4 1 1')).toEqual([4, 1, 1, 4, 1, 1]);
    expect(dash('none')).toEqual([]);
    expect(dash('0 0')).toEqual([]);
    expect(dash('4 -1')).toEqual([]);
  });
});

describe('the page box', () => {
  it('maps a viewBox into the declared size, centred and uniformly scaled by default', () => {
    const page = readSvgVector(
      svg('<line x2="10" stroke="#000"/>', 'width="200" height="100" viewBox="0 0 10 10"')
    );
    expect(page).toMatchObject({ width: 200, height: 100 });
    expect(page.strokes[0]).toMatchObject({ a: [50, 0], b: [150, 0], width: 10 });
  });

  it.each([
    ['xMinYMin meet', [0, 0, 100, 0]],
    ['xMaxYMax meet', [100, 0, 200, 0]],
    ['xMidYMid slice', [0, -50, 200, -50]],
    ['none', [0, 0, 200, 0]],
  ])('preserveAspectRatio %s', (par, expected) => {
    const page = readSvgVector(
      svg(
        '<line x2="10" y1="0" y2="0" stroke="#000"/>',
        `width="200" height="100" viewBox="0 0 10 10" preserveAspectRatio="${par}"`
      )
    );
    const s = page.strokes[0];
    expect([...s.a, ...s.b]).toEqual(expected);
  });

  it('honours a viewBox origin and units in the size', () => {
    const page = readSvgVector(
      svg(
        '<line x1="-10" y1="-10" x2="0" y2="-10" stroke="#000"/>',
        'width="1in" height="1in" viewBox="-10 -10 20 20"'
      )
    );
    expect(page).toMatchObject({ width: 96, height: 96 });
    expect(page.strokes[0]).toMatchObject({ a: [0, 0], b: [48, 0] });
  });

  it('takes the size from the strokes when the file states none', () => {
    const page = readSvgVector(
      '<svg xmlns="http://www.w3.org/2000/svg"><line x2="400" y2="250" stroke="#000"/></svg>'
    );
    expect(page).toMatchObject({ width: 400, height: 250 });
  });
});

describe('use', () => {
  it('draws a referenced element at x and y, and what is only defined is not drawn', () => {
    const page = read(
      '<defs><line id="a" x2="10" stroke="#000"/><g id="g"><line id="b" y2="10" stroke="#00f"/><use href="#a" x="1" y="1"/></g></defs><use href="#g" x="20" y="30" transform="translate(1)"/>'
    );
    expect(page.strokes.map((s) => [...s.a, ...s.b, s.color])).toEqual([
      [21, 30, 21, 40, '#0000ff'],
      [22, 31, 32, 31, '#000000'],
    ]);
  });

  it('inherits style from the use element', () => {
    const page = read(
      '<defs><line id="a" x2="10"/></defs><use href="#a" stroke="#f00" stroke-width="4"/>'
    );
    expect(page.strokes[0]).toMatchObject({ color: '#ff0000', width: 4 });
  });

  it('reads a symbol only through a use', () => {
    const page = read(
      '<symbol id="s"><line x2="10" stroke="#000"/></symbol><use xlink:href="#s" x="5"/>'
    );
    expect(page.strokes.map((s) => s.a)).toEqual([[5, 0]]);
  });

  it('ignores a reference to anything outside the document, and survives a loop', () => {
    expect(
      read('<use href="https://example.com/a.svg#x"/><use href="other.svg#x"/>').strokes
    ).toEqual([]);
    expect(read('<g id="g"><line x2="5" stroke="#000"/><use href="#g"/></g>').strokes).toHaveLength(
      1
    );
    const a = read(
      '<g id="a"><use href="#b"/></g><g id="b"><line x2="5" stroke="#000"/><use href="#a"/></g><use href="#a"/>'
    );
    expect(a.strokes.length).toBeLessThan(40);
  });
});

describe('style', () => {
  it('uses attributes, then style rules, then inline style, and inherits from groups', () => {
    const page = read(
      '<style>.a { stroke: #00f; } #i { stroke: #0f0; } line { stroke-width: 2; }</style>' +
        '<g stroke="#f00" stroke-width="9"><line id="i" class="a" x2="1"/><line class="a" x2="2"/><line x2="3"/><line x2="4" style="stroke:#fff;stroke-width:5"/></g>'
    );
    expect(page.strokes.map((s) => [s.color, s.width])).toEqual([
      ['#00ff00', 2],
      ['#0000ff', 2],
      ['#ff0000', 2],
      ['#ffffff', 5],
    ]);
  });

  it('lets !important beat the inline style, and later rules beat earlier ones of equal weight', () => {
    const page = read(
      '<style>.a { stroke: #111 } .a { stroke: #222 } .b { stroke: #333 !important }</style><line class="a" x2="1"/><line class="b" x2="2" style="stroke:#999"/>'
    );
    expect(page.strokes.map((s) => s.color)).toEqual(['#222222', '#333333']);
  });

  it('skips at-rules and rules it cannot match', () => {
    const page = read(
      '<style>@import url(https://example.com/x.css); @media print { line { stroke: #f00 } } line[ { stroke: #0f0 } .a { stroke: #00f }</style><line class="a" x2="1"/>'
    );
    expect(page.strokes[0].color).toBe('#0000ff');
  });

  it('reads colour names, short hex, rgb() and currentColor, and leaves a gradient unknown', () => {
    const color = (stroke: string, extra = '') =>
      read(`<g color="#102030" ${extra}><line x2="1" stroke="${stroke}"/></g>`).strokes[0].color;
    expect(color('crimson')).toBe('#dc143c');
    expect(color('#abc')).toBe('#aabbcc');
    expect(color('rgb(255, 128, 0)')).toBe('#ff8000');
    expect(color('rgb(100%, 0%, 0%)')).toBe('#ff0000');
    expect(color('currentColor')).toBe('#102030');
    expect(color('url(#grad)')).toBeNull();
  });

  it('reads a thin filled rectangle as a line from its fill', () => {
    const page = read(
      '<rect x="10" y="20" width="50" height="1" fill="#f00"/><rect x="10" y="30" width="50" height="20" fill="#f00"/>' +
        '<path d="M0 60 L40 60 L40 61 L0 61 Z" fill="#00f" transform="rotate(90)"/><rect x="0" y="70" width="40" height="1"/>'
    );
    expect(page.strokes).toHaveLength(3);
    expect(page.strokes[0]).toMatchObject({
      a: [10, 20.5],
      b: [60, 20.5],
      color: '#ff0000',
      width: 1,
      fromFill: true,
    });
    const [x1, y1, x2, y2] = [...page.strokes[1].a, ...page.strokes[1].b].map(
      (n) => Math.round(n * 100) / 100
    );
    expect([x1, y1, x2, y2]).toEqual([-60.5, 0, -60.5, 40]);
    expect(page.strokes[2]).toMatchObject({ color: '#000000', fromFill: true });
  });
});

describe('what is not drawn', () => {
  it.each([
    ['display none', '<line x2="9" stroke="#000" display="none"/>'],
    ['display none on a group', '<g style="display:none"><line x2="9" stroke="#000"/></g>'],
    ['visibility hidden', '<line x2="9" stroke="#000" visibility="hidden"/>'],
    ['zero width', '<line x2="9" stroke="#000" stroke-width="0"/>'],
    ['no stroke', '<line x2="9"/>'],
    ['stroke none', '<line x2="9" stroke="none"/>'],
    ['zero opacity', '<g opacity="0"><line x2="9" stroke="#000"/></g>'],
    ['zero stroke opacity', '<line x2="9" stroke="#000" stroke-opacity="0"/>'],
    ['defs', '<defs><line x2="9" stroke="#000"/></defs>'],
    ['a clip path', '<clipPath id="c"><line x2="9" stroke="#000"/></clipPath>'],
    ['text', '<text><tspan>x</tspan></text>'],
    ['a zero-length line', '<line stroke="#000"/>'],
  ])('%s', (_name, body) => {
    expect(read(body).strokes).toEqual([]);
  });

  it('lets a child switch visibility back on', () => {
    const page = read(
      '<g visibility="hidden"><line x2="9" stroke="#000"/><line x2="8" stroke="#000" visibility="visible"/></g>'
    );
    expect(page.strokes.map((s) => s.b[0])).toEqual([8]);
  });
});

describe('what it refuses and what it never does', () => {
  it('throws a typed error for text that is not an SVG document', () => {
    for (const text of [
      '',
      'hello',
      '<svg',
      '<html xmlns="http://www.w3.org/1999/xhtml"></html>',
      '<svg><line></svg>',
    ]) {
      expect(() => readSvgVector(text)).toThrowError(VectorImportError);
      try {
        readSvgVector(text);
      } catch (error) {
        expect((error as VectorImportError).code).toBe('not-svg');
      }
    }
  });

  it('does not run script, fetch, or add anything to the page', () => {
    const before = document.documentElement.outerHTML;
    const fetched: unknown[] = [];
    const originalFetch = globalThis.fetch;
    globalThis.fetch = ((...args: unknown[]) => {
      fetched.push(args);
      return Promise.reject(new Error('no network'));
    }) as typeof fetch;
    (globalThis as Record<string, unknown>).svgScriptRan = false;
    try {
      const page = read(
        '<script>globalThis.svgScriptRan = true</script><line x2="9" stroke="#000" onload="globalThis.svgScriptRan = true"/>' +
          '<image href="https://example.com/a.png"/><use href="https://example.com/x.svg#a"/>'
      );
      expect(page.strokes).toHaveLength(1);
    } finally {
      globalThis.fetch = originalFetch;
    }
    expect(fetched).toEqual([]);
    expect((globalThis as Record<string, unknown>).svgScriptRan).toBe(false);
    expect(document.documentElement.outerHTML).toBe(before);
  });
});
