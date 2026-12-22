import { useInstructionsDialogStore } from '../../cp-workspace/instructions/instructionsDialogStore';
import { InstructionsDialog } from './InstructionsDialog';

/** Mounted once at the app root: the dialog while the store says it is open. */
export function InstructionsDialogMount() {
  const open = useInstructionsDialogStore((state) => state.open);
  const returnFocus = useInstructionsDialogStore((state) => state.returnFocus);
  return open ? <InstructionsDialog returnFocus={returnFocus} /> : null;
}
