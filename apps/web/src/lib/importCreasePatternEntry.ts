/**
 * The window event that opens the Import crease pattern dialog, as
 * `file.detectCpImage` opens Detect: what the command opens is a surface of its
 * own, not store state the dispatcher could call into.
 */
export const IMPORT_CP_OPEN_EVENT = 'ori-studio:import-crease-pattern';

export function openImportCreasePattern(): void {
  window.dispatchEvent(new CustomEvent(IMPORT_CP_OPEN_EVENT));
}
