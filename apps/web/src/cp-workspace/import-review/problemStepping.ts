import type { OristudioCpDiagnosticEntry } from '../../engine/oristudioCpTypes';
import { cpDiagnosticClass } from '../diagnostics/severity';

/** The entries that are problems with the pattern: errors and warnings, not the undecided or unexamined. */
export function problemEntries(
  entries: readonly OristudioCpDiagnosticEntry[]
): OristudioCpDiagnosticEntry[] {
  return entries.filter((e) => {
    const kind = cpDiagnosticClass(e);
    return kind === 'error' || kind === 'warning';
  });
}

/**
 * The problem a step lands on, wrapping at either end. With none active the
 * first step goes to the first problem and a step back to the last.
 */
export function steppedProblem(
  problems: readonly OristudioCpDiagnosticEntry[],
  activeId: string | null,
  direction: 1 | -1
): OristudioCpDiagnosticEntry | null {
  if (problems.length === 0) return null;
  const at = problems.findIndex((p) => p.id === activeId);
  if (at < 0) return direction === 1 ? problems[0] : problems[problems.length - 1];
  return problems[(at + direction + problems.length) % problems.length];
}
