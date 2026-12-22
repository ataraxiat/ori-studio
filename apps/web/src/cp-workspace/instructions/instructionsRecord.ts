/**
 * What the app keeps of a Make instructions run: the plan, and what the app
 * knows about it. Every output (the dialog, the cards, the Fold sequence, the
 * Diagram) is built from this one record, so they cannot disagree.
 *
 * Freshness is derived, never stored: it compares the record with the pattern
 * and the build as they are now.
 */
import type { FoldDraftOutcome } from './runInstructions';
import type { SequenceCapabilities } from './instructionsPort';
import type { Plan } from './planTypes';
import { readFoldDraft, readPlan, writePlan } from './readPlan';

export type BuiltOutputKind = 'cards' | 'fold-sequence' | 'diagram';

export interface BuiltOutput {
  readonly kind: BuiltOutputKind;
  /** The Fold sequence a `fold-sequence` output installed, so the Diagram can pull from it. */
  readonly sequenceId?: string;
  /** `Date.now()` when it was built. */
  readonly at: number;
}

export interface InstructionsRecord {
  readonly plan: Plan;
  /** `projectCpRevision(document)` when the run started. */
  readonly cpRevision: string;
  readonly madeWith: {
    readonly engineVersion: number;
    readonly toolVersion: string;
    readonly moveSearch: boolean;
  };
  readonly foldDraft: FoldDraftOutcome;
  /** What this record has built, for the dialog to name. */
  readonly built: readonly BuiltOutput[];
}

export type Freshness = 'fresh' | 'pattern-changed' | 'engine-changed';

/**
 * Whether the record still describes the pattern and the build in hand. A plan
 * for a pattern that has since changed is still a true plan for the revision it
 * names, so this only says so: the outputs stay available.
 */
export function instructionsFreshness(
  record: Pick<InstructionsRecord, 'cpRevision' | 'madeWith'>,
  cpRevision: string,
  build: Pick<SequenceCapabilities, 'engineVersion' | 'toolVersion'>
): Freshness {
  if (record.cpRevision !== cpRevision) return 'pattern-changed';
  if (
    record.madeWith.engineVersion !== build.engineVersion ||
    record.madeWith.toolVersion !== build.toolVersion
  ) {
    return 'engine-changed';
  }
  return 'fresh';
}

export function recordOf(
  outcome: { readonly plan: Plan; readonly foldDraft: FoldDraftOutcome },
  cpRevision: string,
  build: SequenceCapabilities
): InstructionsRecord {
  return {
    plan: outcome.plan,
    cpRevision,
    madeWith: {
      engineVersion: build.engineVersion,
      toolVersion: build.toolVersion,
      moveSearch: build.moveSearch,
    },
    foldDraft: outcome.foldDraft,
    built: [],
  };
}

/** The record as the project file keeps it (`artifacts.instructions.value`). */
export interface InstructionsArtifactV1 {
  readonly v: 1;
  readonly plan: unknown;
  readonly cpRevision: string;
  readonly madeWith: InstructionsRecord['madeWith'];
  readonly foldDraft: unknown;
  readonly built: readonly BuiltOutput[];
}

export function encodeInstructionsRecord(record: InstructionsRecord): InstructionsArtifactV1 {
  return {
    v: 1,
    plan: writePlan(record.plan),
    cpRevision: record.cpRevision,
    madeWith: record.madeWith,
    foldDraft: record.foldDraft,
    built: record.built,
  };
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}

function readBuilt(value: unknown): BuiltOutput[] {
  if (!Array.isArray(value)) return [];
  return value.flatMap((entry): BuiltOutput[] => {
    if (!isRecord(entry) || typeof entry.at !== 'number') return [];
    if (entry.kind !== 'cards' && entry.kind !== 'fold-sequence' && entry.kind !== 'diagram') {
      return [];
    }
    return [
      {
        kind: entry.kind,
        at: entry.at,
        ...(typeof entry.sequenceId === 'string' ? { sequenceId: entry.sequenceId } : {}),
      },
    ];
  });
}

/**
 * The record a file holds, or null when it is not one this build can read: a
 * newer version, or a plan the boundary parse refuses. A lost record costs one
 * Make instructions run, so it is dropped rather than failing the open.
 */
export function decodeInstructionsRecord(value: unknown): InstructionsRecord | null {
  if (!isRecord(value) || value.v !== 1) return null;
  const made = value.madeWith;
  if (
    typeof value.cpRevision !== 'string' ||
    !isRecord(made) ||
    typeof made.engineVersion !== 'number' ||
    typeof made.toolVersion !== 'string' ||
    typeof made.moveSearch !== 'boolean'
  ) {
    return null;
  }
  try {
    const plan = readPlan(value.plan);
    const draft = value.foldDraft;
    const foldDraft: FoldDraftOutcome =
      isRecord(draft) && isRecord(draft.refused)
        ? {
            refused: {
              step: Number(draft.refused.step),
              reason: String(draft.refused.reason),
            },
          }
        : readFoldDraft(draft, plan);
    return {
      plan,
      cpRevision: value.cpRevision,
      madeWith: {
        engineVersion: made.engineVersion,
        toolVersion: made.toolVersion,
        moveSearch: made.moveSearch,
      },
      foldDraft,
      built: readBuilt(value.built),
    };
  } catch {
    return null;
  }
}
