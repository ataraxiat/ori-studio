/**
 * The store-bound half of building a record's outputs: the existing pulls into
 * the Diagram, the Fold slice and the Fold session's replay. Everything that
 * decides what is built is in `buildInstructionsOutputs.ts`; this binds it.
 *
 * The pulls fire the analytics events they always have. None is added here.
 */
import type { TFunction } from 'i18next';
import {
  pullFromReferences,
  referencesCardPicture,
  type PulledCard,
} from '../../diagram/references/referencesPulledSteps';
import { DEFAULT_DIAGRAM_STYLE, stepsOf } from '../../diagram/document/diagramDocument';
import { foldTurnTarget } from '../../diagram/fold/foldTurnTarget';
import type { FoldPullTarget } from '../../diagram/fold/foldPull';
import { isFoldTurnOp, isLockedStep } from '../../fold/document/foldSequenceDocument';
import { useWorkspaceStore } from '../../store/workspaceStore';
import { shownFoldSequence } from '../../store/workspaceStore/foldState';
import { loadFold } from '../../workspaces/foldGateway';
import { ensureCpSheetIndex } from '../sheets/cpSheetIndex';
import { sheetRegions } from '../sheets/cpSheetRegions';
import type { OutputDeps } from './buildInstructionsOutputs';

type Outline = readonly (readonly [number, number])[];

/** The rim of the pattern's paper: the sheet with the most area, as corners in model space. */
async function paperOutline(): Promise<Outline | null> {
  const document = useWorkspaceStore.getState().oristudioCpDocument?.document;
  const sheets = await ensureCpSheetIndex(document).catch(() => null);
  if (!sheets) return null;
  const area = (ring: readonly { x: number; y: number }[]) =>
    Math.abs(
      ring.reduce((sum, p, i) => {
        const q = ring[(i + 1) % ring.length]!;
        return sum + p.x * q.y - q.x * p.y;
      }, 0)
    ) / 2;
  const rings = sheetRegions(sheets).flatMap((region) => region.boundary.slice(0, 1));
  const largest = rings.sort((a, b) => area(b) - area(a))[0];
  return largest ? largest.map((p) => [p.x, p.y] as const) : null;
}

export function storeOutputDeps(t: TFunction, foldTitle: string): OutputDeps {
  const state = () => useWorkspaceStore.getState();
  return {
    t,
    foldTitle,
    now: () => Date.now(),
    diagramStepCount: () => {
      const diagram = state().diagram;
      return diagram ? stepsOf(diagram).length : 0;
    },
    appendFoldSequence: (sequence) => state().appendFoldSequence(sequence),
    shownFoldSequenceId: () => shownFoldSequence(state())?.document.id ?? null,
    foldStepIds: (sequenceId) =>
      state()
        .foldSequences.find((held) => held.document.id === sequenceId)
        ?.document.steps.map((node) => node.id) ?? [],

    pullCards: async (cards) => {
      const outline = await paperOutline();
      if (!outline) return 'refused';
      const pulled: PulledCard[] = [];
      for (const card of cards) {
        const picture = referencesCardPicture(card);
        if (!picture) return 'refused';
        pulled.push({ card, picture, way: null });
      }
      const outcome = await pullFromReferences({
        cards: pulled,
        outline,
        mode: 'find',
        settings: null,
        plan: null,
        anchor: { kind: 'end' },
      });
      return outcome.status === 'pulled' ? 'pulled' : 'refused';
    },

    captureFoldSteps: async (sequenceId, requests) => {
      const store = state();
      const shown = shownFoldSequence(store);
      if (!shown || shown.document.id !== sequenceId || store.diagramReadOnly) return null;
      const fold = await loadFold();
      const session = fold.foldSession();
      const style = store.diagram?.style ?? DEFAULT_DIAGRAM_STYLE;
      const captured = [];
      const release = session.retain();
      try {
        for (const { foldStepId, planStep, moment, side } of requests) {
          const node = shown.document.steps.find((step) => step.id === foldStepId);
          if (!node) return null;
          const target: FoldPullTarget =
            moment === 'before' && !isLockedStep(node) && isFoldTurnOp(node.op)
              ? foldTurnTarget(node.id, node.op)
              : { kind: 'step', step: foldStepId, moment };
          const { sent } = await fold.pullFoldTargets(session, sequenceId, [target], {
            t,
            style,
            side,
          });
          const entry = sent[0];
          if (!entry) return null;
          captured.push({ planStep, entry });
        }
      } finally {
        release();
      }
      return captured;
    },

    pullFoldEntries: async (entries) => {
      const store = state();
      const pulled = store.pullFoldDiagramSteps(
        entries,
        { kind: 'end' },
        { loadId: store.diagramLoadId, label: 'Add steps from instructions' }
      );
      return pulled ? 'pulled' : 'refused';
    },
  };
}
