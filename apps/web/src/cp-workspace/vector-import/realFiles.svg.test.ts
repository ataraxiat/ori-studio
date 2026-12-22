// @vitest-environment jsdom
import { describe, expect, it } from 'vitest';
import { decodeSvgText } from '../../lib/svgImage';
import { chooseRoute } from './route';
import { readSvgVector } from './svgReader';
import { importThrough, repoFileBytes } from './testSupport';

const read = (path: string) => readSvgVector(decodeSvgText(repoFileBytes(path)));

/**
 * SVG crease patterns written by other programs (Flat-Folder, Illustrator), kept
 * in the repo for other tests. These check that the reader meets what real
 * exporters write, which a fixture written for this reader cannot.
 */
describe('crease patterns other programs wrote', () => {
  it('Flat-Folder crane.svg: a DOCTYPE, a Latin-1 declaration, style attributes and named colours', () => {
    const page = read('tests/fixtures/flat-folder/crane.svg');
    expect(page).toMatchObject({ width: 1000, height: 1000, curves: 0, images: 0 });
    expect(page.strokes).toHaveLength(129);
    const colours = new Set(page.strokes.map((s) => s.color));
    expect(colours).toEqual(new Set(['#000000', '#0000ff', '#808080', '#ff0000']));
    expect(
      page.strokes.filter((s) => s.color === '#ff0000').every((s) => s.dash.join() === '15,10')
    ).toBe(true);
    expect(chooseRoute(page).route).toBe('vector');
  });

  it.each([
    ['tests/fixtures/origami-simulator/popupSimple.svg', 108],
    ['tests/fixtures/origami-simulator/miura-ori.svg', 3],
    ['tests/fixtures/origami-simulator/huffmanStarsTriangles.svg', 3],
  ])('Illustrator %s', (path, minimum) => {
    const page = read(path);
    expect(page.strokes.length).toBeGreaterThanOrEqual(minimum);
    expect(page.strokes.every((s) => Number.isFinite(s.a[0] + s.a[1] + s.b[0] + s.b[1]))).toBe(
      true
    );
  });

  it('popupSimple.svg: finds the rectangle, groups by colour, and suggests red and blue', () => {
    const imported = importThrough(read('tests/fixtures/origami-simulator/popupSimple.svg'));
    expect(imported.best.evidence.kind).toBe('outline');
    const meaningOf = (color: string) =>
      imported.suggestions[imported.groups.findIndex((g) => g.color?.toLowerCase() === color)]
        ?.meaning;
    expect(meaningOf('#ff0000')).toBe('mountain');
    expect(meaningOf('#0000ff')).toBe('valley');
    expect(meaningOf('#000000')).toBe('border');
  });
});
