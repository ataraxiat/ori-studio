/**
 * Whether Edit is showing the review of a crease pattern that was just imported.
 *
 * A review belongs to one load of one document: it is for as long as the
 * document it began on stays, so opening another file or starting a new pattern
 * ends it without anyone having to say so (`reviewIsLive`). The review bar reads
 * this; nothing else is held here, because the picture, the creases and the
 * foldability problems are all in the document already.
 */
import { create } from 'zustand';
import { useWorkspaceStore } from '../../store/workspaceStore';

export interface ImportReview {
  /** The imported file's name, for the bar to say what is under review. */
  sourceName: string;
  /** The source picture under the pattern, when the route placed one. */
  underlayId: string | null;
  /** The document load the review began on. */
  loadSerial: number;
}

interface ImportReviewState {
  review: ImportReview | null;
  /** Start reviewing the document as it is now. */
  begin: (review: Pick<ImportReview, 'sourceName' | 'underlayId'>) => void;
  end: () => void;
}

export const useImportReviewStore = create<ImportReviewState>((set) => ({
  review: null,
  begin: (review) =>
    set({
      review: {
        ...review,
        loadSerial: useWorkspaceStore.getState().oristudioCpDocument?.loadSerial ?? -1,
      },
    }),
  end: () => set({ review: null }),
}));

/** A review is live while the document it began on is the one open. */
export function reviewIsLive(review: ImportReview | null, loadSerial: number | null): boolean {
  return review !== null && loadSerial !== null && review.loadSerial === loadSerial;
}
