import { describe, expect, it } from 'vitest';
import { findCreasePatterns } from './creasePatternFinder';
import { toFoldText } from './foldText';
import { loadPdf, readPdfVector } from './pdfReader';
import { chooseRoute } from './route';
import {
  fixtureBytes,
  geometryError,
  importThrough,
  kabutoReference,
  mapReference,
} from './testSupport';
import type { Point } from './vectorTypes';

const reference = kabutoReference();

async function readPage(name: string, pageNumber = 1) {
  const doc = await loadPdf(fixtureBytes(name));
  try {
    return await readPdfVector(doc, pageNumber);
  } finally {
    await doc.close();
  }
}

async function expectRoundTrip(name: string, pageNumber = 1, expected = reference) {
  const page = await readPage(name, pageNumber);
  const imported = importThrough(page);
  expect(chooseRoute(page, imported.best.corners)).toMatchObject({
    route: 'vector',
    reason: 'enough-lines',
  });
  expect(imported.best.evidence).toMatchObject({ kind: 'outline', enclosed: 20, connected: 20 });
  const error = geometryError(expected, imported.cleaned.segments);
  expect(error.max).toBeLessThan(1e-3);
  expect(imported.cleaned.segments).toHaveLength(expected.length);
  expect(JSON.parse(toFoldText(imported.cleaned.segments)).edges_vertices).toHaveLength(
    expected.length
  );
  return { page, imported, error };
}

describe('PDF fixtures read back', () => {
  it('kabuto-rgb.pdf: RGB colours and a title and footer around the pattern', async () => {
    const { page, imported } = await expectRoundTrip('kabuto-rgb.pdf');
    expect(page.strokes).toHaveLength(37);
    expect(imported.inBox).toHaveLength(36);
    expect(imported.suggestions.map((s) => s.meaning).sort()).toEqual([
      'border',
      'mountain',
      'valley',
    ]);
    expect(imported.suggestions.some((s) => s.mountainValleyAmbiguous)).toBe(false);
  });

  it('kabuto-form-cmyk-rotated.pdf: a form matrix, CMYK, dashes, and a page turned a quarter', async () => {
    const turned = mapReference(reference, ([x, y]): Point => [1 - y, x]);
    const { imported } = await expectRoundTrip('kabuto-form-cmyk-rotated.pdf', 1, turned);
    expect(imported.groups.map((g) => g.dashClass).sort()).toEqual(['dash-dot', 'dashed', 'solid']);
    expect(imported.suggestions.map((s) => s.meaning).sort()).toEqual([
      'border',
      'mountain',
      'valley',
    ]);
    const meaning = (dashClass: string) =>
      imported.suggestions[imported.groups.findIndex((g) => g.dashClass === dashClass)].meaning;
    expect([meaning('dash-dot'), meaning('dashed'), meaning('solid')]).toEqual([
      'mountain',
      'valley',
      'border',
    ]);
  });

  it('kabuto-thin-fills.pdf: every line a filled rectangle under a rotation', async () => {
    const { page, imported } = await expectRoundTrip('kabuto-thin-fills.pdf');
    expect(page.strokes.every((s) => s.fromFill)).toBe(true);
    expect(imported.suggestions.map((s) => s.meaning).sort()).toEqual([
      'border',
      'mountain',
      'valley',
    ]);
  });

  it('multipage.pdf: a title page, the pattern, a scan', async () => {
    const title = await readPage('multipage.pdf', 1);
    expect(chooseRoute(title)).toMatchObject({ route: 'raster', reason: 'too-few-lines' });
    expect(findCreasePatterns(title)[0].evidence.kind).toBe('page');
    await expectRoundTrip('multipage.pdf', 2);
    const scan = await readPage('multipage.pdf', 3);
    expect(chooseRoute(scan)).toEqual({ route: 'raster', reason: 'image-only', usableLines: 0 });
  });

  it('two-patterns.pdf: both are offered, the larger first', async () => {
    const page = await readPage('two-patterns.pdf');
    const found = findCreasePatterns(page).filter((c) => c.evidence.connected === 20);
    expect(found).toHaveLength(2);
    expect(found[0].evidence.area).toBeGreaterThan(found[1].evidence.area);
    const [big, small] = found.map((c) => c.corners[0]);
    expect(big[0]).toBeLessThan(small[0]);
    expect(page.strokes).toHaveLength(72);
  });

  it('no-pattern.pdf: no outline with creases in it, so the whole page and the raster route', async () => {
    const page = await readPage('no-pattern.pdf');
    expect(findCreasePatterns(page)).toMatchObject([{ evidence: { kind: 'page' } }]);
    expect(chooseRoute(page)).toMatchObject({ route: 'raster', reason: 'too-few-lines' });
  });

  it('scan.pdf: one picture and a frame, so the raster route', async () => {
    const page = await readPage('scan.pdf');
    expect(page).toMatchObject({ images: 1 });
    expect(chooseRoute(page)).toMatchObject({ route: 'raster', reason: 'image-only' });
  });
});
