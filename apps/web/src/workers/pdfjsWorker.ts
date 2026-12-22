/**
 * pdfjs-dist's own worker for the vector PDF reader
 * (`cp-workspace/vector-import/pdfjsHost.ts`). Importing the legacy build's
 * worker module is all it takes: the module starts itself when it finds it is
 * in a worker, so the PDF's parsing never runs on the page's thread.
 */
import 'pdfjs-dist/legacy/build/pdf.worker.min.mjs';
