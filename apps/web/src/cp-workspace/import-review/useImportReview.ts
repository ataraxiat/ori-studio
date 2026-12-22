/**
 * Everything the review bar reads and does: whether a review is on, the source
 * picture's opacity and visibility, the foldability problems to step through, and
 * whether Continue may be pressed. State lives in the stores; this binds it.
 */
import { useCallback, useMemo } from 'react';
import { handleMenuAction } from '../../commands/menuActions';
import { useWorkspaceStore } from '../../store/workspaceStore';
import { isImageAnnotation } from '../annotations/annotation';
import { useCpDiagnosticList } from '../diagnostics/useCpDiagnosticList';
import { countCpDiagnosticErrors } from '../diagnostics/severity';
import { creaseRoleOf } from '../references/creaseRole';
import { continueBlocks, type ContinueBlock } from './continueGate';
import { reviewIsLive, useImportReviewStore } from './importReviewStore';
import { problemEntries, steppedProblem } from './problemStepping';

export interface ImportReviewBinding {
  sourceName: string;
  underlay: { opacity: number; hidden: boolean } | null;
  problems: { checking: boolean; count: number; position: number | null };
  blocks: ContinueBlock[];
  setOpacity: (opacity: number) => void;
  toggleUnderlay: () => void;
  step: (direction: 1 | -1) => void;
  proceed: () => void;
  dismiss: () => void;
}

export function useImportReview(): ImportReviewBinding | null {
  const review = useImportReviewStore((state) => state.review);
  const end = useImportReviewStore((state) => state.end);
  const loadSerial = useWorkspaceStore((state) => state.oristudioCpDocument?.loadSerial ?? null);
  const annotations = useWorkspaceStore((state) => state.oristudioCpAnnotations);
  const updateAnnotation = useWorkspaceStore((state) => state.updateAnnotation);
  const camv = useWorkspaceStore((state) => state.oristudioCpCamvResult);
  const camvStale = useWorkspaceStore((state) => state.oristudioCpCamvStale);
  const lines = useWorkspaceStore(
    (state) => state.oristudioCpDocument?.document.crease_pattern.line_segments
  );
  const { entries, activeId, selectDiagnostic } = useCpDiagnosticList();

  const live = reviewIsLive(review, loadSerial);
  const underlayImage = useMemo(
    () =>
      live && review?.underlayId
        ? annotations.find((a) => a.id === review.underlayId && isImageAnnotation(a))
        : undefined,
    [annotations, live, review]
  );
  const unassignedCount = useMemo(
    () => (lines ?? []).filter((line) => creaseRoleOf(line) === 'unassigned').length,
    [lines]
  );
  const problems = useMemo(() => problemEntries(entries), [entries]);
  const checked = camv !== null && !camvStale;
  const blocks = useMemo(
    () =>
      continueBlocks({
        checked,
        errorCount: countCpDiagnosticErrors(camv?.diagnostic_entries),
        unassignedCount,
      }),
    [camv, checked, unassignedCount]
  );

  const underlayId = underlayImage?.id;
  const setOpacity = useCallback(
    (opacity: number) => underlayId && updateAnnotation(underlayId, { opacity }),
    [underlayId, updateAnnotation]
  );
  const hidden = underlayImage?.hidden ?? false;
  const toggleUnderlay = useCallback(
    () => underlayId && updateAnnotation(underlayId, { hidden: !hidden }),
    [hidden, underlayId, updateAnnotation]
  );
  const step = useCallback(
    (direction: 1 | -1) => {
      const next = steppedProblem(problems, activeId, direction);
      if (next) selectDiagnostic(next.id);
    },
    [activeId, problems, selectDiagnostic]
  );
  const proceed = useCallback(() => void handleMenuAction('cp.makeInstructions'), []);

  if (!live || !review) return null;
  const position = problems.findIndex((p) => p.id === activeId);
  return {
    sourceName: review.sourceName,
    underlay: underlayImage ? { opacity: underlayImage.opacity, hidden } : null,
    problems: {
      checking: !checked,
      count: problems.length,
      position: position < 0 ? null : position + 1,
    },
    blocks,
    setOpacity,
    toggleUnderlay,
    step,
    proceed,
    dismiss: end,
  };
}
