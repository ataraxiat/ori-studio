import { useCallback } from 'react';
import { useTranslation } from 'react-i18next';
import { reportError } from '../../monitoring';
import { foldImportView } from '../../fold/io/foldImportLayerOrder';
import { openLayerOrderDialog } from '../../layer-order/dialog/layerOrderDialogGateway';
import { useWorkspaceStore } from '../../store/workspaceStore';
import {
  loadSequenceCapabilities,
  openSequenceSession,
} from '../../store/workspaceStore/sequenceRuntime';
import { buildCards, buildDiagram, buildFoldSequence } from './buildInstructionsOutputs';
import { exportPatternForInstructions } from './exportPatternForInstructions';
import {
  askForListedForm,
  setBuilding,
  setRunRefusal,
  setVerbRefusal,
} from './instructionsDialogStore';
import { storeOutputDeps } from './instructionsOutputDeps';
import { DEFAULT_INSTRUCTION_LIMITS } from './instructionsPort';
import type { BuiltOutputKind } from './instructionsRecord';
import {
  instructionsRecordOf,
  markInstructionsBuilt,
  rememberInstructionsRecord,
} from './instructionsRecordStore';
import {
  cancelInstructionsRun,
  instructionsRunSnapshot,
  requestInstructionsStop,
} from './instructionsRuns';
import { formChooser } from './layerOrderChoice';
import { startInstructions, type StartDeps } from './startInstructions';

/** What Make instructions is bound to: the worker runtime, the store and the Layer order dialog. */
export const instructionsStartDeps: StartDeps = {
  openSession: openSequenceSession,
  exportPattern: exportPatternForInstructions,
  capabilities: loadSequenceCapabilities,
  chooseForm: (signal) =>
    formChooser(
      {
        openLayerOrder: openLayerOrderDialog,
        view: () => foldImportView(useWorkspaceStore.getState()),
        chooseFromList: askForListedForm,
      },
      signal
    ),
  limits: DEFAULT_INSTRUCTION_LIMITS,
  currentLoadSerial: () => useWorkspaceStore.getState().oristudioCpDocument?.loadSerial ?? null,
  keep: rememberInstructionsRecord,
  refuse: setRunRefusal,
};

/** The dialog's verbs, bound: Make, Stop, Cancel, and the three outputs. */
export function useInstructionsRun() {
  const { t } = useTranslation();

  const make = useCallback(() => {
    void startInstructions(instructionsStartDeps).catch((error: unknown) =>
      reportError(error, { surface: 'instructions:run' })
    );
  }, []);

  const stop = useCallback(() => {
    const run = instructionsRunSnapshot();
    if (run) requestInstructionsStop(run.runId);
  }, []);

  const cancel = useCallback(() => {
    const run = instructionsRunSnapshot();
    if (run) cancelInstructionsRun(run.runId);
  }, []);

  const build = useCallback(
    async (kind: BuiltOutputKind) => {
      const serial = useWorkspaceStore.getState().oristudioCpDocument?.loadSerial;
      const record = serial === undefined ? null : instructionsRecordOf(serial);
      if (serial === undefined || !record) return;
      setVerbRefusal(null);
      setBuilding(kind);
      try {
        const deps = storeOutputDeps(
          t,
          t('dialogs:instructions.foldTitle', 'Folding instructions')
        );
        const result =
          kind === 'cards'
            ? await buildCards(record, deps)
            : kind === 'fold-sequence'
              ? buildFoldSequence(record, deps)
              : await buildDiagram(record, deps);
        if (result.status === 'refused') {
          setVerbRefusal({ kind, reason: result.reason, step: result.step });
          return;
        }
        for (const output of result.outputs) markInstructionsBuilt(serial, output);
      } catch (error) {
        reportError(error, { surface: 'instructions:build', tags: { output: kind } });
        setVerbRefusal({ kind, reason: 'capture-failed' });
      } finally {
        setBuilding(null);
      }
    },
    [t]
  );

  return { make, stop, cancel, build };
}
