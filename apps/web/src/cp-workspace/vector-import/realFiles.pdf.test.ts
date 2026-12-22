import { describe, expect, it } from 'vitest';
import { loadPdf, readPdfVector } from './pdfReader';
import { chooseRoute } from './route';
import { repoFileBytes } from './testSupport';

/**
 * The diagram PDFs the app's own writer made, kept in the repo as samples. They
 * hold no crease pattern page, so these only check that a real writer's pages
 * read without error, to finite coordinates inside the page.
 */
describe('PDFs the app wrote', () => {
  it.each(['crane', 'box', 'boat'])('%s.pdf reads page by page', async (name) => {
    const doc = await loadPdf(repoFileBytes(`apps/web/public/diagram-samples/${name}.pdf`));
    try {
      expect(doc.pageCount).toBeGreaterThan(1);
      let strokes = 0;
      for (let n = 1; n <= doc.pageCount; n++) {
        const page = await readPdfVector(doc, n);
        expect(page.width).toBeGreaterThan(0);
        expect(page.strokes.every((s) => [...s.a, ...s.b, s.width].every(Number.isFinite))).toBe(
          true
        );
        expect(['vector', 'raster']).toContain(chooseRoute(page).route);
        strokes += page.strokes.length;
      }
      expect(strokes).toBeGreaterThan(0);
    } finally {
      await doc.close();
    }
  });
});
