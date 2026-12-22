/**
 * The pdfjs-dist module, the way the app loads it. Kept apart from the reader
 * so the library, which is large, is one lazy chunk (`pdfjsHost-*.js`), and so
 * a test can hand the reader the module without a worker.
 *
 * The legacy build is the one that ships as well as the one tests run, so a
 * passing fixture test is about the code a user gets. Its worker is bundled
 * with the app (`workers/pdfjsWorker.ts`) and never fetched from anywhere else.
 * One worker serves one document and ends with it: pdfjs refuses a second
 * document on a port it has already used.
 */
import * as pdfjs from 'pdfjs-dist/legacy/build/pdf.mjs';

export type Pdfjs = typeof pdfjs;

export interface PdfjsSession {
  pdfjs: Pdfjs;
  /** Absent where there are no workers (Node, jsdom); pdfjs then runs its own in-process. */
  worker: InstanceType<Pdfjs['PDFWorker']> | undefined;
  end(): void;
}

export function startPdfjs(): PdfjsSession {
  if (typeof Worker === 'undefined') return { pdfjs, worker: undefined, end: () => undefined };
  const port = new Worker(new URL('../../workers/pdfjsWorker.ts', import.meta.url), {
    type: 'module',
  });
  // pdfjs types `port` as `null | undefined` though it takes the Worker (its JSDoc is wrong).
  const worker = new pdfjs.PDFWorker({ port } as unknown as ConstructorParameters<
    typeof pdfjs.PDFWorker
  >[0]);
  return { pdfjs, worker, end: () => port.terminate() };
}
