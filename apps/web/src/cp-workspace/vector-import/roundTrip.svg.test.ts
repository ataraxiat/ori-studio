// @vitest-environment jsdom
import { describe, expect, it } from 'vitest';
import { toFoldText } from './foldText';
import { chooseRoute } from './route';
import { readSvgVector } from './svgReader';
import { findCreasePatterns } from './creasePatternFinder';
import { fixtureText, geometryError, importThrough, kabutoReference } from './testSupport';

const reference = kabutoReference();
const count = (meaning: string) => reference.filter((s) => s.meaning === meaning).length;

/** Reading a fixture back and cleaning it up must give the pattern it was drawn from. */
function expectRoundTrip(name: string) {
  const page = readSvgVector(fixtureText(name));
  const imported = importThrough(page);
  expect(chooseRoute(page, imported.best.corners)).toMatchObject({
    route: 'vector',
    reason: 'enough-lines',
  });
  expect(imported.best.evidence).toMatchObject({ kind: 'outline', enclosed: 20, connected: 20 });
  expect(imported.cleaned.paper).toEqual({ width: 1, height: 1 });
  const error = geometryError(reference, imported.cleaned.segments);
  expect(error.max).toBeLessThan(1e-3);
  expect(imported.cleaned.segments).toHaveLength(reference.length);
  expect(JSON.parse(toFoldText(imported.cleaned.segments)).edges_vertices).toHaveLength(
    reference.length
  );
  return { page, imported, error };
}

describe('SVG fixtures read back', () => {
  it('kabuto-basic.svg: colours, a viewBox and millimetres', () => {
    const { page, imported } = expectRoundTrip('kabuto-basic.svg');
    expect(page.strokes).toHaveLength(36);
    expect(page.width).toBeCloseTo((120 * 96) / 25.4, 6);
    expect(imported.suggestions.map((s) => s.meaning).sort()).toEqual([
      'border',
      'mountain',
      'valley',
    ]);
    expect(imported.suggestions.some((s) => s.mountainValleyAmbiguous)).toBe(false);
    expect(imported.groups.find((g) => g.color === '#e00000')?.strokes).toHaveLength(
      count('mountain')
    );
  });

  it('kabuto-styled.svg: a style sheet, use, a tilt and decoys, with meaning from dashes alone', () => {
    const { page, imported } = expectRoundTrip('kabuto-styled.svg');
    expect(page.strokes).toHaveLength(36 + 4);
    expect(page.strokes.some((s) => s.color === '#ff00ff' || s.color === '#00aa00')).toBe(false);
    const [c0, c1] = imported.best.corners;
    expect((Math.atan2(c1[1] - c0[1], c1[0] - c0[0]) * 180) / Math.PI).toBeCloseTo(20, 4);
    expect(imported.groups.map((g) => g.dashClass).sort()).toEqual(['dash-dot', 'dashed', 'solid']);
    const meaning = (dashClass: string) =>
      imported.suggestions[imported.groups.findIndex((g) => g.dashClass === dashClass)].meaning;
    expect([meaning('dash-dot'), meaning('dashed'), meaning('solid')]).toEqual([
      'mountain',
      'valley',
      'border',
    ]);
    expect(imported.inBox).toHaveLength(36);
  });

  it('kabuto-thin-fills.svg: every line a thin filled shape, off-origin viewBox, scaled', () => {
    const { page, imported } = expectRoundTrip('kabuto-thin-fills.svg');
    expect(page.strokes.every((s) => s.fromFill)).toBe(true);
    expect(page).toMatchObject({ width: 800, height: 640 });
    expect(imported.suggestions.map((s) => s.meaning).sort()).toEqual([
      'border',
      'mountain',
      'valley',
    ]);
  });

  it('image-only.svg: no lines, one picture, so the raster route', () => {
    const page = readSvgVector(fixtureText('image-only.svg'));
    expect(page).toMatchObject({ strokes: [], images: 1, curves: 0 });
    expect(chooseRoute(page)).toEqual({ route: 'raster', reason: 'image-only', usableLines: 0 });
    expect(findCreasePatterns(page)).toMatchObject([{ evidence: { kind: 'page' } }]);
  });
});
