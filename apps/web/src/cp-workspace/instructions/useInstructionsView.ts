import { useEffect, useMemo, useState, useSyncExternalStore } from 'react';
import { projectCpRevision } from '../../fold/collapse/projectCpRevision';
import { useWorkspaceStore } from '../../store/workspaceStore';
import { loadSequenceCapabilities } from '../../store/workspaceStore/sequenceRuntime';
import {
  useInstructionsDialogStore,
  type ListedFormsChoice,
  type RunRefusal,
  type VerbRefusal,
} from './instructionsDialogStore';
import type { SequenceCapabilities } from './instructionsPort';
import {
  instructionsFreshness,
  type BuiltOutputKind,
  type Freshness,
  type InstructionsRecord,
} from './instructionsRecord';
import {
  instructionsRecordOf,
  instructionsRecordVersion,
  subscribeInstructionsRecord,
} from './instructionsRecordStore';
import {
  instructionsRunSnapshot,
  subscribeInstructionsRun,
  type InstructionsRun,
} from './instructionsRuns';

/** Everything the dialog shows, read from where each part lives. */
export interface InstructionsView {
  readonly run: InstructionsRun | null;
  readonly record: InstructionsRecord | null;
  /** What this build's sequencer is; null until it has been read, or when this build has none. */
  readonly capabilities: SequenceCapabilities | null;
  readonly freshness: Freshness | null;
  readonly refusal: RunRefusal | null;
  readonly listChoice: ListedFormsChoice | null;
  readonly building: BuiltOutputKind | null;
  readonly verbRefusal: VerbRefusal | null;
}

function useCapabilities(): SequenceCapabilities | null {
  const [capabilities, setCapabilities] = useState<SequenceCapabilities | null>(null);
  useEffect(() => {
    let current = true;
    loadSequenceCapabilities().then(
      (read) => current && setCapabilities(read),
      () => undefined
    );
    return () => {
      current = false;
    };
  }, []);
  return capabilities;
}

export function useInstructionsView(): InstructionsView {
  const run = useSyncExternalStore(subscribeInstructionsRun, instructionsRunSnapshot);
  useSyncExternalStore(subscribeInstructionsRecord, instructionsRecordVersion);
  const dialog = useInstructionsDialogStore();
  const pattern = useWorkspaceStore((state) => state.oristudioCpDocument?.document ?? null);
  const loadSerial = useWorkspaceStore((state) => state.oristudioCpDocument?.loadSerial ?? null);
  const capabilities = useCapabilities();
  const revision = useMemo(() => (pattern ? projectCpRevision(pattern) : null), [pattern]);
  const record = loadSerial === null ? null : instructionsRecordOf(loadSerial);
  const freshness =
    record && revision !== null && capabilities
      ? instructionsFreshness(record, revision, capabilities)
      : record && revision !== null && record.cpRevision !== revision
        ? 'pattern-changed'
        : null;
  return {
    run,
    record,
    capabilities,
    freshness,
    refusal: dialog.refusal,
    listChoice: dialog.listChoice,
    building: dialog.building,
    verbRefusal: dialog.verbRefusal,
  };
}
