import type { CpImageCrop } from '../cp-workspace/images/cpImage';
import type { OpenBinaryFileResult } from '../platform/fileService';

/**
 * The window event that opens the Detect dialog. `File ▸ Detect CP from
 * Image…` dispatches it bare; the canvas-image entry dispatches it with a
 * {@link CpDetectCanvasImageDetail} so the dialog opens on the crop step with
 * the image already loaded.
 */
export const CP_DETECT_OPEN_EVENT = 'ori-studio:detect-cp-image';

/**
 * A reference image handed to the Detect dialog from the Edit canvas.
 *
 * Carries the annotation's capped data URL rather than a `File`: the original
 * bytes are gone once an image is imported (`cpImageImport.ts`), and the
 * rectifier downsizes to 1024 px anyway. `crop` is the annotation's, so an
 * image the user cropped on canvas is detected as cropped. `annotationId` lets
 * the dialog report back to the suggestion pill and, once the pattern is
 * imported, register it onto the image.
 */
export interface CpDetectCanvasImageDetail {
  source: 'canvas-suggestion';
  annotationId: string;
  image: {
    src: string;
    naturalWidth: number;
    naturalHeight: number;
    crop: CpImageCrop;
  };
}

export function isCpDetectCanvasImageDetail(value: unknown): value is CpDetectCanvasImageDetail {
  if (typeof value !== 'object' || value === null) return false;
  const detail = value as Partial<CpDetectCanvasImageDetail>;
  return (
    detail.source === 'canvas-suggestion' &&
    typeof detail.annotationId === 'string' &&
    typeof detail.image === 'object' &&
    detail.image !== null &&
    typeof detail.image.src === 'string'
  );
}

/** Open the Detect dialog on a canvas image. */
export function openCpDetectWithCanvasImage(detail: CpDetectCanvasImageDetail): void {
  window.dispatchEvent(new CustomEvent(CP_DETECT_OPEN_EVENT, { detail }));
}

/**
 * An image the Import crease pattern dialog hands to Detect: a PDF page it
 * rendered, an image-only SVG it drew, or a PNG, JPEG or WebP the owner chose
 * there. The dialog opens on the rights gate with the picture loaded, as a drop
 * would leave it.
 */
export interface CpDetectImageFileDetail {
  source: 'import-dialog';
  file: OpenBinaryFileResult;
}

export function isCpDetectImageFileDetail(value: unknown): value is CpDetectImageFileDetail {
  if (typeof value !== 'object' || value === null) return false;
  const detail = value as Partial<CpDetectImageFileDetail>;
  return (
    detail.source === 'import-dialog' &&
    typeof detail.file === 'object' &&
    detail.file !== null &&
    detail.file.bytes instanceof Uint8Array
  );
}

/** Open the Detect dialog on an image the caller already has. */
export function openCpDetectWithImageFile(file: OpenBinaryFileResult): void {
  const detail: CpDetectImageFileDetail = { source: 'import-dialog', file };
  window.dispatchEvent(new CustomEvent(CP_DETECT_OPEN_EVENT, { detail }));
}
