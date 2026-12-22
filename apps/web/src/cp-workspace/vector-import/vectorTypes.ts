/**
 * What both vector readers produce: straight strokes in page coordinates, so
 * everything after the readers (route, finder, meaning, clean-up) is blind to
 * whether the file was an SVG or a PDF.
 */

export type Point = [number, number];

/** One straight stroke in page coordinates (y down), after every transform. */
export interface VectorStroke {
  a: Point;
  b: Point;
  /** `#rrggbb`, null when the colour is unknown (a pattern or gradient). */
  color: string | null;
  /** Page units, after transforms. */
  width: number;
  /** Page units; empty for a solid line. */
  dash: number[];
  /** Source order. */
  order: number;
  /** A thin filled rectangle read as a line. */
  fromFill: boolean;
}

export interface VectorPage {
  /** The page box, page units. */
  width: number;
  height: number;
  strokes: VectorStroke[];
  /** Curved pieces ignored, reported to the owner. */
  curves: number;
  /** Embedded raster images, for routing. */
  images: number;
}

export type VectorImportErrorCode =
  'not-svg' | 'pdf-encrypted' | 'pdf-damaged' | 'pdf-unreadable' | 'page-out-of-range';

/** A file the readers refuse; the UI maps `code` to words. */
export class VectorImportError extends Error {
  constructor(
    readonly code: VectorImportErrorCode,
    message: string
  ) {
    super(message);
    this.name = 'VectorImportError';
  }
}
