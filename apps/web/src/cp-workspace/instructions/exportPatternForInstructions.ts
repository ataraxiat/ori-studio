/**
 * The crease pattern in Edit as the Make instructions session reads it: the
 * FOLD export Fold's Import CP is also given (`fold/collapse/projectCpImport.ts`),
 * with the revision it was read at, so a pattern edited meanwhile is not mistaken
 * for the one the plan is for.
 *
 * Fold's import hands the engine only this text and lets the engine make the
 * kernel's CP JSON from it, so the session's two inputs are the one export.
 */
import { projectCpRevision } from '../../fold/collapse/projectCpRevision';
import { useWorkspaceStore } from '../../store/workspaceStore';
import { exportOristudioCpDocumentAsFold } from '../../store/workspaceStore/oristudioCpRuntime';
import type { ExportedPattern } from './startInstructions';

export async function exportPatternForInstructions(): Promise<ExportedPattern | null> {
  const before = useWorkspaceStore.getState().oristudioCpDocument;
  if (!before) return null;
  const cpRevision = projectCpRevision(before.document);
  const foldText = await exportOristudioCpDocumentAsFold();
  const after = useWorkspaceStore.getState().oristudioCpDocument;
  if (!after || after.loadSerial !== before.loadSerial) return null;
  if (projectCpRevision(after.document) !== cpRevision) return null;
  return { input: { foldText, cpJson: foldText }, cpRevision, loadSerial: before.loadSerial };
}
