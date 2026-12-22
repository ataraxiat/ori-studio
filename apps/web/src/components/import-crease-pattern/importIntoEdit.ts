/**
 * Put a cleaned crease pattern into Edit with its source picture under it.
 *
 * The creases go in through Import (Add), as the detector's do, so the owner's
 * own work is never overwritten. The picture is drawn first and the document is
 * only touched once it exists, so a failure to draw leaves everything as it was.
 * The picture is then placed through the maps in `underlayFrame`: the page
 * through `pageToPaper` into the raster, the raster onto the bounds the kernel
 * says the import occupies. Two history entries result: one undo takes the
 * picture off and the next takes the creases.
 */
import { useLayoutStore } from '../../store/layoutStore';
import { useWorkspaceStore } from '../../store/workspaceStore';
import { lastOristudioCpImportAddPlacement } from '../../store/workspaceStore/oristudioCpRuntime';
import { bottomAnnotationZ } from '../../cp-workspace/annotations/annotation';
import { cpCamera } from '../../cp-workspace/renderer/cpCameraRegistry';
import {
  commitAnnotationEdit,
  createSourceUnderlay,
} from '../../cp-workspace/images/sourceUnderlay';
import { useImportReviewStore } from '../../cp-workspace/import-review/importReviewStore';
import type { Matrix } from '../../cp-workspace/vector-import/affine';
import type { CleanSegment } from '../../cp-workspace/vector-import/cleanUp';
import { toFoldText } from '../../cp-workspace/vector-import/foldText';
import type { RenderedPicture } from '../../cp-workspace/vector-import/pageRender';
import {
  boundsOfPoints,
  placementOnPaper,
  underlayBox,
  type UnderlayFrame,
} from '../../cp-workspace/vector-import/underlayFrame';

export interface ImportIntoEditRequest {
  segments: readonly CleanSegment[];
  /** The page picture, already drawn through `frame`. */
  picture: RenderedPicture;
  frame: UnderlayFrame;
  filename: string;
  sourceName: string;
  label: string;
  /** What to say when the kernel refuses the pattern and gives no reason. */
  failure: string;
}

/** Placement of the picture on the imported paper, or null when the paper has no extent. */
export function underlayPlacement(
  segments: readonly CleanSegment[],
  placed: { minX: number; minY: number; maxX: number; maxY: number } | null,
  frame: UnderlayFrame
): ReturnType<typeof underlayBox> | null {
  const imported = boundsOfPoints(segments.flatMap((s) => [s.a, s.b]));
  if (!imported || !placed) return null;
  const placement: Matrix | null = placementOnPaper(imported, placed);
  return placement ? underlayBox(frame, placement) : null;
}

export async function importIntoEdit(request: ImportIntoEditRequest): Promise<void> {
  const workspace = useWorkspaceStore.getState();
  await workspace.ensureEditCreasePattern();
  const before = useWorkspaceStore.getState().oristudioCpAnnotations;
  const merged = await useWorkspaceStore.getState().importAddOristudioCpText({
    text: toFoldText(request.segments),
    format: 'fold',
    filename: request.filename,
    label: request.label,
    // Unassigned creases stay unassigned: assigning them is the owner's step
    // before instructions, not something the import may decide.
    unassignedAsAuxiliary: false,
  });
  if (!merged) {
    throw new Error(useWorkspaceStore.getState().oristudioCpError ?? request.failure);
  }
  const placed = lastOristudioCpImportAddPlacement()?.bounds ?? null;
  const box = underlayPlacement(request.segments, placed, request.frame);
  const store = useWorkspaceStore.getState();
  let underlayId: string | null = null;
  if (box) {
    const underlay = createSourceUnderlay({
      src: request.picture.src,
      naturalWidth: request.picture.width,
      naturalHeight: request.picture.height,
      ...box,
      bottomZ: bottomAnnotationZ(before),
    });
    commitAnnotationEdit(store, before, { add: [underlay] }, request.label);
    underlayId = underlay.id;
  }
  useImportReviewStore.getState().begin({ sourceName: request.sourceName, underlayId });
  useLayoutStore.getState().activateWorkspace('edit');
  if (placed) cpCamera()?.frameModelBounds(placed);
}
