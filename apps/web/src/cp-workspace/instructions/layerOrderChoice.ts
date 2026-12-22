/**
 * Choosing the finished form a plan is made for.
 *
 * One form is taken as it is. Several go to the existing Layer order dialog,
 * opened on the session's `LayerOpening` the way Fold's Import CP opens it
 * (`fold/io/foldImportLayerOrder.ts`), and its answer goes back through
 * `pickFromDialog`. The request leaves out `surface`, which only picks the
 * dialog's own wording and analytics, and the Hold still pin, which has no
 * bearing on which order is chosen.
 *
 * When the dialog cannot open on this pattern (`import_layer_unavailable`), or
 * is busy or will not load, the owner is shown the numbered list with the front
 * and back pictures instead.
 *
 * No React: the dialog and the list are reached through `FormChoiceDeps`.
 */
import { layerOrderSourceOf } from '../../lib/layerOrder/layerOrderSource';
import type { LayerOrderRequest } from '../../lib/layerOrder/layerOrderRequest';
import { DEFAULT_FOLDED_MODEL } from '../../lib/orieditaNativeMetadata';
import { foldLayerOrderLook, type FoldImportView } from '../../fold/io/foldImportLayerOrder';
import type { LayerOrderDialogOutcome } from '../../layer-order/dialog/layerOrderDialogGateway';
import {
  isRefused,
  type InstructionsForms,
  type InstructionsSessionPort,
  type LayerOpening,
  type Refused,
} from './instructionsPort';
import type { FormChoice } from './runInstructions';

/** What the numbered list needs to show: how many forms, and how to get each one's pictures. */
export interface ListedFormsAsk {
  readonly forms: InstructionsForms;
  readonly pictures: (listed: number) => Promise<{ front: string; back: string } | Refused>;
}

export interface FormChoiceDeps {
  readonly openLayerOrder: (
    request: LayerOrderRequest,
    options: { readonly signal?: AbortSignal }
  ) => Promise<LayerOrderDialogOutcome>;
  readonly view: () => FoldImportView;
  /** Show the numbered list, and answer the number chosen, or `cancelled`. */
  readonly chooseFromList: (
    ask: ListedFormsAsk,
    signal: AbortSignal
  ) => Promise<number | 'cancelled'>;
}

/** The Layer order request for a session's opening: Fold's look, no record, no surface, no pin, no turn. */
export function instructionsLayerOrderRequest(
  opening: LayerOpening,
  view: FoldImportView
): LayerOrderRequest {
  return {
    source: layerOrderSourceOf(opening.source, DEFAULT_FOLDED_MODEL),
    record: null,
    look: foldLayerOrderLook(opening.look, view),
    shown: opening.shown,
    rotate: false,
  };
}

async function pickListed(port: InstructionsSessionPort, listed: number): Promise<FormChoice> {
  const picked = await port.pickListed(listed);
  return isRefused(picked) ? picked : 'picked';
}

async function chooseFromList(
  port: InstructionsSessionPort,
  forms: InstructionsForms,
  deps: FormChoiceDeps,
  signal: AbortSignal
): Promise<FormChoice> {
  const listed = await deps.chooseFromList(
    { forms, pictures: (i) => port.formPictures(i) },
    signal
  );
  return listed === 'cancelled' ? 'cancelled' : pickListed(port, listed);
}

/**
 * The run driver's `chooseForm`, over `deps`. `signal` withdraws whichever of
 * the two the owner is looking at when the run is cancelled.
 */
export function formChooser(deps: FormChoiceDeps, signal: AbortSignal) {
  return async (port: InstructionsSessionPort, forms: InstructionsForms): Promise<FormChoice> => {
    if (forms.count.orders === 1) return pickListed(port, 0);
    const opening = await port.layerOpening();
    if (isRefused(opening)) {
      return opening.refusal.code === 'import_layer_unavailable'
        ? chooseFromList(port, forms, deps, signal)
        : opening;
    }
    const outcome = await deps.openLayerOrder(instructionsLayerOrderRequest(opening, deps.view()), {
      signal,
    });
    switch (outcome.kind) {
      case 'applied': {
        const { applied } = outcome;
        const picked = await port.pickFromDialog(applied.source.digest, applied.relations);
        return isRefused(picked) ? picked : 'picked';
      }
      case 'unchanged':
        // The dialog opens on the first listed form, so Apply with no change keeps it.
        return pickListed(port, 0);
      case 'cancelled':
        return 'cancelled';
      case 'busy':
      case 'unavailable':
        return chooseFromList(port, forms, deps, signal);
    }
  };
}
