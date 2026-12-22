/**
 * The Instructions dialog's own small state: whether it is open, what the
 * last run said when it did not end in a plan, the numbered list of forms when
 * the owner is choosing from it, and what an output verb is doing.
 *
 * The record is not here (`instructionsRecordStore.ts`) and the live run is not
 * here (`instructionsRuns.ts`): the dialog reads each where it lives.
 */
import { create } from 'zustand';
import type { BuiltOutputKind } from './instructionsRecord';
import type { ListedFormsAsk } from './layerOrderChoice';
import type { OutputRefusal } from './buildInstructionsOutputs';
import type { InstructionsStage } from './runInstructions';

/** A run that ended without a plan: the engine's words, and where it stopped. */
export interface RunRefusal {
  readonly stage: InstructionsStage;
  readonly code: string;
  readonly message: string;
}

export interface ListedFormsChoice {
  readonly ask: ListedFormsAsk;
  readonly answer: (choice: number | 'cancelled') => void;
}

export interface VerbRefusal {
  readonly kind: BuiltOutputKind;
  readonly reason: OutputRefusal;
  readonly step?: number;
}

interface InstructionsDialogState {
  readonly open: boolean;
  readonly returnFocus: HTMLElement | null;
  readonly refusal: RunRefusal | null;
  readonly listChoice: ListedFormsChoice | null;
  /** The verb being built now, so its button says so and the others wait. */
  readonly building: BuiltOutputKind | null;
  readonly verbRefusal: VerbRefusal | null;
}

export const useInstructionsDialogStore = create<InstructionsDialogState>()(() => ({
  open: false,
  returnFocus: null,
  refusal: null,
  listChoice: null,
  building: null,
  verbRefusal: null,
}));

const store = useInstructionsDialogStore;

export function openInstructionsDialog(): void {
  const active = typeof document === 'undefined' ? null : document.activeElement;
  store.setState({
    open: true,
    returnFocus: active instanceof HTMLElement ? active : null,
    verbRefusal: null,
  });
}

export function closeInstructionsDialog(): void {
  const { listChoice } = store.getState();
  store.setState({ open: false, listChoice: null, verbRefusal: null });
  listChoice?.answer('cancelled');
}

export function setRunRefusal(refusal: RunRefusal | null): void {
  store.setState({ refusal });
}

export function setBuilding(building: BuiltOutputKind | null): void {
  store.setState({ building });
}

export function setVerbRefusal(verbRefusal: VerbRefusal | null): void {
  store.setState({ verbRefusal });
}

/**
 * Show the numbered list of forms and wait for the owner's pick. `signal` ends
 * the ask as Cancel does; so does closing the dialog.
 */
export function askForListedForm(
  ask: ListedFormsAsk,
  signal: AbortSignal
): Promise<number | 'cancelled'> {
  return new Promise((resolve) => {
    if (signal.aborted) return resolve('cancelled');
    const answer = (choice: number | 'cancelled') => {
      signal.removeEventListener('abort', withdraw);
      if (store.getState().listChoice?.answer === answer) store.setState({ listChoice: null });
      resolve(choice);
    };
    const withdraw = () => answer('cancelled');
    signal.addEventListener('abort', withdraw, { once: true });
    store.setState({ listChoice: { ask, answer } });
  });
}

export function resetInstructionsDialogForTests(): void {
  store.setState({
    open: false,
    returnFocus: null,
    refusal: null,
    listChoice: null,
    building: null,
    verbRefusal: null,
  });
}
