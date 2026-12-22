/**
 * A Fold draft as a Fold sequence the owner can open and replay.
 *
 * The draft's ops are the Fold wire ops exactly as the bridge serializes them,
 * which is the shape the sequence file stores, so the sequence is built as a
 * file record and read by the file's own reader: nothing here knows what an op
 * means, and an op this build cannot read comes back locked and refuses the
 * whole sequence rather than installing a hole.
 *
 * No fold-direction word is made here. The installed sequence is replayed by
 * the Fold workspace, and its step words come from what the replay landed.
 */
import {
  FOLD_SEQUENCE_FORMAT_VERSION,
  isLockedStep,
  randomFoldId,
  rectangleShape,
  type FoldIdFactory,
  type FoldPaperShape,
} from '../../fold/document/foldSequenceDocument';
import { readFoldSequence, type HeldFoldSequence } from '../../fold/document/foldSequenceFile';
import type { FoldDraft, Plan } from './planTypes';

/** The paper the draft was made on: the plan's sheet, or the square when it names none. */
function paperShapeOf(plan: Pick<Plan, 'creasing'>): FoldPaperShape {
  const sheet = plan.creasing?.sheet;
  if (!sheet || Math.abs(sheet.width - sheet.height) < 1e-9) return { kind: 'square' };
  return rectangleShape(sheet.width, sheet.height) ?? { kind: 'square' };
}

export type FoldSequenceOfDraft =
  | {
      readonly status: 'ok';
      readonly sequence: HeldFoldSequence;
      readonly stepIds: readonly string[];
    }
  | { readonly status: 'unreadable'; readonly step: number };

export function foldSequenceOfDraft(
  plan: Pick<Plan, 'start' | 'creasing'>,
  draft: FoldDraft,
  title: string,
  newId: FoldIdFactory = randomFoldId
): FoldSequenceOfDraft {
  const stepIds = draft.steps.map(() => newId('fstep'));
  const raw = {
    formatVersion: FOLD_SEQUENCE_FORMAT_VERSION,
    id: newId('fold'),
    title,
    paper: { shape: paperShapeOf(plan), startSide: plan.start },
    steps: draft.steps.map((step, i) => ({
      id: stepIds[i],
      parent: i === 0 ? null : stepIds[i - 1],
      op: step.op,
    })),
  };
  const held = readFoldSequence(raw, { newId });
  if (!held || held.readOnlyRaw !== null) return { status: 'unreadable', step: 0 };
  const locked = held.document.steps.findIndex((node) => isLockedStep(node));
  if (locked >= 0) return { status: 'unreadable', step: draft.steps[locked]!.planStep };
  if (held.document.steps.length !== draft.steps.length) return { status: 'unreadable', step: 0 };
  return { status: 'ok', sequence: held, stepIds };
}
