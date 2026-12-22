import { describe, expect, it } from 'vitest';
import { loadPdf, readPdfVector } from './pdfReader';
import { fixtureBytes, kabutoReference } from './testSupport';
import { VectorImportError, type VectorImportErrorCode } from './vectorTypes';

async function readAll(name: string) {
  const doc = await loadPdf(fixtureBytes(name));
  try {
    const pages = [];
    for (let n = 1; n <= doc.pageCount; n++) pages.push(await readPdfVector(doc, n));
    return pages;
  } finally {
    await doc.close();
  }
}

async function codeOf(promise: Promise<unknown>): Promise<VectorImportErrorCode | 'no error'> {
  try {
    await promise;
    return 'no error';
  } catch (error) {
    expect(error).toBeInstanceOf(VectorImportError);
    return (error as VectorImportError).code;
  }
}

describe('readPdfVector', () => {
  it('reads a page in page coordinates, y down, with colour and width', async () => {
    const [page] = await readAll('kabuto-rgb.pdf');
    const reference = kabutoReference();
    expect(page).toMatchObject({ width: 612, height: 792, curves: 0, images: 0 });
    expect(page.strokes).toHaveLength(reference.length + 1);
    const count = (color: string) => page.strokes.filter((s) => s.color === color).length;
    expect(count('#ff0000')).toBe(reference.filter((s) => s.meaning === 'mountain').length);
    expect(count('#0000ff')).toBe(reference.filter((s) => s.meaning === 'valley').length);
    expect(count('#000000')).toBe(reference.filter((s) => s.meaning === 'border').length);
    const widths = new Set(page.strokes.filter((s) => s.color === '#ff0000').map((s) => s.width));
    expect([...widths].map((w) => Math.round(w * 100) / 100)).toEqual([1.2]);
    const xs = page.strokes.filter((s) => s.color !== '#808080').flatMap((s) => [s.a[0], s.b[0]]);
    const ys = page.strokes.filter((s) => s.color !== '#808080').flatMap((s) => [s.a[1], s.b[1]]);
    expect([Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)]).toEqual([
      90, 490, 150, 550,
    ]);
  });

  it('applies a form matrix, reads CMYK and grey, scales dashes, and turns with the page', async () => {
    const [page] = await readAll('kabuto-form-cmyk-rotated.pdf');
    expect(page).toMatchObject({ width: 420, height: 595 });
    expect(page.strokes).toHaveLength(kabutoReference().length);
    const dashes = new Set(
      page.strokes.map((s) => s.dash.map((n) => Math.round(n * 100) / 100).join(' '))
    );
    expect(dashes).toEqual(new Set(['', '4 2.4', '4.8 1.6 0.8 1.6']));
    const xs = page.strokes.flatMap((s) => [s.a[0], s.b[0]]);
    const ys = page.strokes.flatMap((s) => [s.a[1], s.b[1]]);
    expect(
      [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)].map(Math.round)
    ).toEqual([40, 360, 40, 360]);
  });

  it('reads thin filled rectangles as lines', async () => {
    const [page] = await readAll('kabuto-thin-fills.pdf');
    expect(page.strokes).toHaveLength(kabutoReference().length);
    expect(page.strokes.every((s) => s.fromFill)).toBe(true);
    expect(page.strokes.every((s) => Math.abs(s.width - 0.8) < 1e-3)).toBe(true);
  });

  it('reads each page of a multi-page file, counting its images and curves', async () => {
    const pages = await readAll('multipage.pdf');
    expect(pages.map((p) => [p.strokes.length, p.images, p.curves])).toEqual([
      [2, 0, 0],
      [36, 0, 0],
      [0, 1, 0],
    ]);
    const none = await readAll('no-pattern.pdf');
    expect(none[0]).toMatchObject({ curves: 2, images: 0 });
    expect(none[0].strokes).toHaveLength(6);
  });

  it('reports the page count without reading a page', async () => {
    const doc = await loadPdf(fixtureBytes('multipage.pdf'));
    expect(doc.pageCount).toBe(3);
    await doc.close();
  });

  it('refuses a page that is not there', async () => {
    const doc = await loadPdf(fixtureBytes('multipage.pdf'));
    for (const n of [0, 4, 1.5, -1])
      expect(await codeOf(readPdfVector(doc, n))).toBe('page-out-of-range');
    await doc.close();
  });

  it('leaves the caller its bytes', async () => {
    const bytes = fixtureBytes('kabuto-rgb.pdf');
    const before = bytes.byteLength;
    const doc = await loadPdf(bytes);
    await doc.close();
    expect(bytes.byteLength).toBe(before);
    expect(String.fromCharCode(...bytes.subarray(0, 5))).toBe('%PDF-');
  });
});

describe('a file it cannot read', () => {
  it('names a PDF that wants a password', async () => {
    expect(await codeOf(loadPdf(fixtureBytes('encrypted.pdf')))).toBe('pdf-encrypted');
  });

  it('names a file that is not a PDF', async () => {
    expect(await codeOf(loadPdf(new TextEncoder().encode('this is not a pdf at all')))).toBe(
      'pdf-damaged'
    );
    expect(await codeOf(loadPdf(new Uint8Array(0)))).toBe('pdf-damaged');
  });

  it('names a PDF cut short', async () => {
    const bytes = fixtureBytes('kabuto-rgb.pdf');
    const code = await codeOf(loadPdf(bytes.subarray(0, Math.floor(bytes.length / 2))));
    expect(['pdf-damaged', 'pdf-unreadable']).toContain(code);
  });
});
