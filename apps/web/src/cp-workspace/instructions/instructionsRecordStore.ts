/**
 * The open document's Make instructions record: at most one, read from the
 * file on open, replaced when a run lands, written back on save.
 *
 * A module side table after `referencesPlanCacheStore.ts`, for the same
 * reasons: the plan is large, and nothing in the workspace store re-renders on
 * it. It answers only to the document it was made for. Every call names the
 * document's load serial, and a call for another one finds the table empty, so
 * a new or imported document can never be shown the last one's plan.
 */
import {
  decodeInstructionsRecord,
  encodeInstructionsRecord,
  type BuiltOutput,
  type InstructionsArtifactV1,
  type InstructionsRecord,
} from './instructionsRecord';

let loadSerial: number | null = null;
let record: InstructionsRecord | null = null;
let version = 0;
const listeners = new Set<() => void>();

function changed(): void {
  version += 1;
  for (const listener of [...listeners]) listener();
}

/** Be told when the record can have changed; returns the way to stop. */
export function subscribeInstructionsRecord(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

/** A number that changes whenever the record can have: a `useSyncExternalStore` snapshot. */
export function instructionsRecordVersion(): number {
  return version;
}

/** The record of document `serial`, or null: another document's is never shown. */
export function instructionsRecordOf(serial: number): InstructionsRecord | null {
  return loadSerial === serial ? record : null;
}

/** The record a file was opened with, for this load of it alone. A file's is a new document's. */
export function installInstructionsRecord(artifact: unknown, serial: number): void {
  loadSerial = serial;
  record = decodeInstructionsRecord(artifact);
  changed();
}

/** A run has landed: its record replaces the document's. */
export function rememberInstructionsRecord(serial: number, next: InstructionsRecord): void {
  loadSerial = serial;
  record = next;
  changed();
}

/** An output was built from the record. Only in the document it was built for. */
export function markInstructionsBuilt(serial: number, output: BuiltOutput): void {
  if (loadSerial !== serial || !record) return;
  record = { ...record, built: [...record.built, output] };
  changed();
}

/** The record to write with document `serial`, or null for none. */
export function instructionsRecordForSave(serial: number): InstructionsArtifactV1 | null {
  return loadSerial === serial && record ? encodeInstructionsRecord(record) : null;
}

export function resetInstructionsRecordForTests(): void {
  loadSerial = null;
  record = null;
  changed();
}
