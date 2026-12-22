/**
 * The source picture under an imported crease pattern: an image annotation that
 * is locked (so it never takes a click meant for the creases over it), sits below
 * every other annotation, and shows at half opacity, as a picture to check the
 * pattern against rather than as the drawing.
 *
 * Both import routes make one. Review & Fix in the detector registers the
 * rectified photo to the paper it detected; the vector import renders the page
 * through the same transform it cleaned the lines with. Where each lands is its
 * own business (`rectifiedUnderlayBox`, `vector-import/underlayFrame`). What
 * they share is what the annotation is, and how it joins the undo history.
 */
import type { CanvasAnnotation } from '../annotations/annotation';
import { createCpImage, type CpImage, type CreateCpImageInput } from './cpImage';

/** The opacity a source underlay starts at. */
export const SOURCE_UNDERLAY_OPACITY = 0.5;

export type SourceUnderlayInput = Pick<
  CreateCpImageInput,
  'src' | 'naturalWidth' | 'naturalHeight' | 'center' | 'width' | 'height' | 'rotation'
> & {
  /** The lowest `z` among the annotations already on the canvas (`bottomAnnotationZ`). */
  bottomZ: number;
};

export function createSourceUnderlay({ bottomZ, ...placement }: SourceUnderlayInput): CpImage {
  return createCpImage({
    ...placement,
    opacity: SOURCE_UNDERLAY_OPACITY,
    locked: true,
    z: bottomZ - 1,
  });
}

/** The store actions an annotation edit needs, so a test can hand in a fake. */
export interface AnnotationEditStore {
  addAnnotation: (annotation: CanvasAnnotation) => void;
  removeAnnotation: (id: string) => void;
  recordAnnotationHistory: (previous: CanvasAnnotation[], label: string) => void;
}

/**
 * Apply an edit to the annotation layer and record it as one history entry.
 *
 * `previous` is the layer from before the import that this edit follows. The
 * import is its own entry (the creases), so recording the layer's change after
 * it makes two: one undo takes the picture off, a second takes the creases.
 * Returns whether anything changed, which is whether an entry was recorded.
 */
export function commitAnnotationEdit(
  store: AnnotationEditStore,
  previous: CanvasAnnotation[],
  edit: { remove?: readonly string[]; add?: readonly CanvasAnnotation[] },
  label: string
): boolean {
  const remove = edit.remove ?? [];
  const add = edit.add ?? [];
  if (remove.length === 0 && add.length === 0) return false;
  for (const id of remove) store.removeAnnotation(id);
  for (const annotation of add) store.addAnnotation(annotation);
  store.recordAnnotationHistory(previous, label);
  return true;
}
