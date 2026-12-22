/**
 * Where the page picture goes so that it lies under the creases it was read from.
 *
 * Three maps, each one the next one's input:
 *
 * 1. `pageToPaper`, from `cleanUp`: page coordinates to the paper's own units,
 *    whatever the box was (turned, scaled, cropped, a square forced exact).
 * 2. The picture is drawn through that map into a raster whose pixels are an
 *    axis-aligned rectangle of paper units ({@link underlayFrame}). Because the
 *    map is applied while drawing, a turned box or a box that was nudged to a
 *    square costs nothing here: the raster is upright and exactly as stretched
 *    as the pattern.
 * 3. The kernel scales the imported FOLD uniformly onto its own canvas and the
 *    import lands where it lands. Both ends of that are known (the bounds of the
 *    FOLD, and the bounds of what the kernel placed), which fixes the one
 *    uniform scale and shift ({@link placementOnPaper}).
 */
import { applyMatrix, compose, type Matrix } from './affine';
import type { Point } from './vectorTypes';

export interface PaperBox {
  minX: number;
  minY: number;
  maxX: number;
  maxY: number;
}

export function boundsOfPoints(points: readonly Point[]): PaperBox | null {
  if (points.length === 0) return null;
  const box = { minX: Infinity, minY: Infinity, maxX: -Infinity, maxY: -Infinity };
  for (const [x, y] of points) {
    box.minX = Math.min(box.minX, x);
    box.minY = Math.min(box.minY, y);
    box.maxX = Math.max(box.maxX, x);
    box.maxY = Math.max(box.maxY, y);
  }
  return box;
}

/**
 * Paper units to document coordinates, from where the FOLD's geometry was
 * (`imported`, paper units) and where the kernel put it (`placed`, document
 * units). The kernel's FOLD import scales by one factor on both axes, so the
 * factor is the same either way; the taller side is used because the kernel
 * reads its scale from the height. Null when the geometry has no extent.
 */
export function placementOnPaper(imported: PaperBox, placed: PaperBox): Matrix | null {
  const importedHeight = imported.maxY - imported.minY;
  const importedWidth = imported.maxX - imported.minX;
  const scale =
    importedHeight > 0
      ? (placed.maxY - placed.minY) / importedHeight
      : importedWidth > 0
        ? (placed.maxX - placed.minX) / importedWidth
        : 0;
  if (!(scale > 0) || !Number.isFinite(scale)) return null;
  return [
    scale,
    0,
    0,
    scale,
    placed.minX - imported.minX * scale,
    placed.minY - imported.minY * scale,
  ];
}

/** How far past the paper's edge, as a share of its longer side, the picture reaches. */
export const UNDERLAY_MARGIN = 0.08;
/** The longest side of the raster, in pixels: the image layer's own cap (`IMAGE_MAX_DIMENSION`). */
export const UNDERLAY_MAX_DIMENSION = 2048;

export interface UnderlayFrame {
  /** Raster size in whole pixels. */
  width: number;
  height: number;
  /** Page coordinates to raster pixels: what the picture is drawn through. */
  pageToPixels: Matrix;
  /** The raster's rectangle, in paper units. */
  paperRect: PaperBox;
}

export function underlayFrame(
  pageToPaper: Matrix,
  paper: { width: number; height: number },
  options: { margin?: number; maxDimension?: number } = {}
): UnderlayFrame {
  const margin = options.margin ?? UNDERLAY_MARGIN;
  const longSide = Math.max(paper.width, paper.height);
  const paperRect: PaperBox = {
    minX: -margin * longSide,
    minY: -margin * longSide,
    maxX: paper.width + margin * longSide,
    maxY: paper.height + margin * longSide,
  };
  const rectWidth = paperRect.maxX - paperRect.minX;
  const rectHeight = paperRect.maxY - paperRect.minY;
  const pixelsPerUnit =
    (options.maxDimension ?? UNDERLAY_MAX_DIMENSION) / Math.max(rectWidth, rectHeight);
  return {
    width: Math.max(1, Math.round(rectWidth * pixelsPerUnit)),
    height: Math.max(1, Math.round(rectHeight * pixelsPerUnit)),
    pageToPixels: compose(
      [
        pixelsPerUnit,
        0,
        0,
        pixelsPerUnit,
        -paperRect.minX * pixelsPerUnit,
        -paperRect.minY * pixelsPerUnit,
      ],
      pageToPaper
    ),
    paperRect,
  };
}

/** The image annotation's box in document coordinates: upright, centred on the raster. */
export function underlayBox(
  frame: UnderlayFrame,
  placement: Matrix
): { center: { x: number; y: number }; width: number; height: number; rotation: number } {
  const [lo, hi] = [
    applyMatrix(placement, [frame.paperRect.minX, frame.paperRect.minY]),
    applyMatrix(placement, [frame.paperRect.maxX, frame.paperRect.maxY]),
  ];
  return {
    center: { x: (lo[0] + hi[0]) / 2, y: (lo[1] + hi[1]) / 2 },
    width: hi[0] - lo[0],
    height: hi[1] - lo[1],
    rotation: 0,
  };
}

/** A point of the page as it lands in the document: the whole chain, for checks. */
export function pageToDocument(pageToPaper: Matrix, placement: Matrix, page: Point): Point {
  return applyMatrix(placement, applyMatrix(pageToPaper, page));
}

/**
 * Where a page point falls in the image annotation's own pixels, read back from
 * the annotation's box rather than from the frame: the alignment a viewer sees.
 */
export function pixelInDocument(
  frame: UnderlayFrame,
  box: ReturnType<typeof underlayBox>,
  pixel: Point
): Point {
  return [
    box.center.x - box.width / 2 + (pixel[0] / frame.width) * box.width,
    box.center.y - box.height / 2 + (pixel[1] / frame.height) * box.height,
  ];
}
