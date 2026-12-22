/**
 * A PDF page as straight strokes in page coordinates. All of the geometry is in
 * `pdfOperators.ts`; this file opens a file and asks pdfjs for one page's
 * operator list, and turns pdfjs's exceptions into `VectorImportError` codes.
 */
import type { PDFDocumentProxy } from 'pdfjs-dist/legacy/build/pdf.mjs';
import type { Matrix } from './affine';
import { pageFromOperators } from './pdfOperators';
import type { PdfjsSession } from './pdfjsHost';
import { VectorImportError, type VectorPage } from './vectorTypes';

/** An opened PDF. Keep it for the pages you read, then `close()` it. */
export interface PdfDocument {
  readonly pageCount: number;
  readonly proxy: PDFDocumentProxy;
  close(): Promise<void>;
}

function importError(reason: unknown): VectorImportError {
  if (reason instanceof VectorImportError) return reason;
  const name = reason instanceof Error ? reason.name : '';
  if (name === 'PasswordException') {
    return new VectorImportError('pdf-encrypted', 'The PDF is protected by a password');
  }
  if (name === 'InvalidPDFException' || name === 'MissingPDFException') {
    return new VectorImportError('pdf-damaged', 'The file is not a readable PDF');
  }
  return new VectorImportError('pdf-unreadable', 'The PDF could not be read');
}

/** The library is a chunk of its own, fetched when the first PDF is opened. */
async function startBundledPdfjs(): Promise<PdfjsSession> {
  return (await import('./pdfjsHost')).startPdfjs();
}

/**
 * Open a PDF from its bytes. The bytes are copied, so the caller keeps them.
 * `start` is how the pdfjs module is brought up; a test can pass its own, the
 * app uses the default with its bundled worker.
 */
export async function loadPdf(
  data: Uint8Array,
  start: () => PdfjsSession | Promise<PdfjsSession> = startBundledPdfjs
): Promise<PdfDocument> {
  const session = await start();
  const task = session.pdfjs.getDocument({
    data: new Uint8Array(data),
    worker: session.worker,
    useSystemFonts: false,
    disableFontFace: true,
    useWorkerFetch: false,
    enableXfa: false,
    verbosity: 0,
  });
  try {
    const proxy = await task.promise;
    return {
      pageCount: proxy.numPages,
      proxy,
      close: async () => {
        await task.destroy();
        session.end();
      },
    };
  } catch (reason) {
    await task.destroy().catch(() => undefined);
    session.end();
    throw importError(reason);
  }
}

/** The straight lines of one page, `pageNumber` counting from 1. */
export async function readPdfVector(doc: PdfDocument, pageNumber: number): Promise<VectorPage> {
  if (!Number.isInteger(pageNumber) || pageNumber < 1 || pageNumber > doc.pageCount) {
    throw new VectorImportError('page-out-of-range', `The PDF has no page ${pageNumber}`);
  }
  try {
    const page = await doc.proxy.getPage(pageNumber);
    const viewport = page.getViewport({ scale: 1 });
    const [list, layers] = await Promise.all([
      page.getOperatorList({ annotationMode: 0 }),
      doc.proxy.getOptionalContentConfig(),
    ]);
    const result = pageFromOperators(
      list,
      {
        width: viewport.width,
        height: viewport.height,
        transform: viewport.transform as unknown as Matrix,
      },
      (group) => layers.isVisible(group as Parameters<typeof layers.isVisible>[0])
    );
    page.cleanup();
    return result;
  } catch (reason) {
    throw importError(reason);
  }
}
