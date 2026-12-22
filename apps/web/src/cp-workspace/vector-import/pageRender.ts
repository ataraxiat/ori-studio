/**
 * A page drawn as pixels: the picture the owner checks the box against, the
 * picture that goes under the imported creases, and the page handed to the
 * detector on the raster route. DOM canvases, so this runs where the dialog
 * does and is exercised in the browser check rather than in jsdom.
 *
 * Every draw takes the matrix from page coordinates (the ones the readers
 * produce, y down, after every transform) to pixels, so the same code serves a
 * whole page at one size and a rotated crop at another.
 */
import { loadSvgImage } from '../../lib/svgImage';
import { IMAGE_JPEG_QUALITY } from '../images/cpImage';
import type { OpenBinaryFileResult } from '../../platform/fileService';
import { matrixScale, type Matrix } from './affine';
import type { PdfDocument } from './pdfReader';
import type { UnderlayFrame } from './underlayFrame';

export type PageSource =
  { kind: 'pdf'; doc: PdfDocument; pageNumber: number } | { kind: 'svg'; bytes: Uint8Array };

export interface PageSize {
  width: number;
  height: number;
}

export interface RenderedPicture {
  /** A data URL. */
  src: string;
  width: number;
  height: number;
}

function canvasOf(width: number, height: number): [HTMLCanvasElement, CanvasRenderingContext2D] {
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  const context = canvas.getContext('2d');
  if (!context) throw new Error('Canvas 2D is unavailable');
  return [canvas, context];
}

/** Draw the page onto `canvas` through `pageToPixels`, on white. */
async function drawPage(
  source: PageSource,
  size: PageSize,
  canvas: HTMLCanvasElement,
  context: CanvasRenderingContext2D,
  pageToPixels: Matrix
): Promise<void> {
  context.fillStyle = '#ffffff';
  context.fillRect(0, 0, canvas.width, canvas.height);
  if (source.kind === 'pdf') {
    const page = await source.doc.proxy.getPage(source.pageNumber);
    try {
      const viewport = page.getViewport({ scale: 1 });
      await page.render({
        canvas,
        viewport,
        transform: [...pageToPixels],
        background: 'rgb(255,255,255)',
      }).promise;
    } finally {
      page.cleanup();
    }
    return;
  }
  const longSide = Math.max(size.width, size.height) * matrixScale(pageToPixels);
  const loaded = await loadSvgImage(
    new Blob([new Uint8Array(source.bytes)], { type: 'image/svg+xml' }),
    Math.min(8192, Math.max(256, Math.ceil(longSide)))
  );
  context.save();
  context.setTransform(...pageToPixels);
  context.drawImage(loaded.image, 0, 0, size.width, size.height);
  context.restore();
}

function scaleToFit(
  size: PageSize,
  maxDimension: number
): { matrix: Matrix; width: number; height: number } {
  const scale = maxDimension / Math.max(size.width, size.height);
  return {
    matrix: [scale, 0, 0, scale, 0, 0],
    width: Math.max(1, Math.round(size.width * scale)),
    height: Math.max(1, Math.round(size.height * scale)),
  };
}

/** The whole page, its longer side `maxDimension` pixels. */
export async function renderPagePicture(
  source: PageSource,
  size: PageSize,
  maxDimension: number
): Promise<RenderedPicture> {
  const fit = scaleToFit(size, maxDimension);
  const [canvas, context] = canvasOf(fit.width, fit.height);
  await drawPage(source, size, canvas, context, fit.matrix);
  return { src: canvas.toDataURL('image/png'), width: fit.width, height: fit.height };
}

/** The page drawn through the underlay frame: upright, in the paper's own proportions. */
export async function renderUnderlay(
  source: PageSource,
  size: PageSize,
  frame: UnderlayFrame
): Promise<RenderedPicture> {
  const [canvas, context] = canvasOf(frame.width, frame.height);
  await drawPage(source, size, canvas, context, frame.pageToPixels);
  return {
    src: canvas.toDataURL('image/jpeg', IMAGE_JPEG_QUALITY),
    width: frame.width,
    height: frame.height,
  };
}

/** The page as a PNG file, for the detector to take as if the owner had picked it. */
export async function renderPageFile(
  source: PageSource,
  size: PageSize,
  name: string,
  maxDimension: number
): Promise<OpenBinaryFileResult> {
  const fit = scaleToFit(size, maxDimension);
  const [canvas, context] = canvasOf(fit.width, fit.height);
  await drawPage(source, size, canvas, context, fit.matrix);
  const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, 'image/png'));
  if (!blob) throw new Error('The page could not be drawn');
  return {
    bytes: new Uint8Array(await blob.arrayBuffer()),
    name,
    path: null,
    mimeType: 'image/png',
  };
}

/** A small picture of PDF page `pageNumber`, `width` pixels across. */
export async function renderPdfThumbnail(
  doc: PdfDocument,
  pageNumber: number,
  width: number
): Promise<string> {
  const page = await doc.proxy.getPage(pageNumber);
  try {
    const viewport = page.getViewport({ scale: 1 });
    const scale = width / viewport.width;
    const [canvas, context] = canvasOf(width, Math.max(1, Math.round(viewport.height * scale)));
    context.fillStyle = '#ffffff';
    context.fillRect(0, 0, canvas.width, canvas.height);
    await page.render({
      canvas,
      viewport: page.getViewport({ scale }),
      background: 'rgb(255,255,255)',
    }).promise;
    return canvas.toDataURL('image/png');
  } finally {
    page.cleanup();
  }
}
