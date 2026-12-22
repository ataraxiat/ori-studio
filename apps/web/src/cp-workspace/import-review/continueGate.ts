/**
 * When Continue (Make instructions) may be pressed, and the words for when it
 * may not.
 *
 * Two things stop it. A pattern with an unassigned crease has nothing for the
 * sequencer to fold, and a pattern the foldability check finds errors in cannot
 * fold flat. Both are named, because a button that is only grey sends the
 * owner looking.
 */
export type ContinueBlock =
  | { kind: 'unassigned'; count: number }
  | { kind: 'not-flat-foldable'; count: number }
  | { kind: 'checking' };

export interface ContinueGateInput {
  /** The foldability check has answered for the pattern as it is. */
  checked: boolean;
  /** Error-severity findings of that check. */
  errorCount: number;
  /** Creases that are neither mountain, valley, border nor auxiliary. */
  unassignedCount: number;
}

export function continueBlocks(input: ContinueGateInput): ContinueBlock[] {
  const blocks: ContinueBlock[] = [];
  if (input.unassignedCount > 0) blocks.push({ kind: 'unassigned', count: input.unassignedCount });
  if (!input.checked) blocks.push({ kind: 'checking' });
  else if (input.errorCount > 0) {
    blocks.push({ kind: 'not-flat-foldable', count: input.errorCount });
  }
  return blocks;
}
