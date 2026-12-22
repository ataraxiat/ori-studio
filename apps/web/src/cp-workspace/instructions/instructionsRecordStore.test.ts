import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  encodeInstructionsRecord,
  instructionsFreshness,
  recordOf,
  type InstructionsRecord,
} from './instructionsRecord';
import {
  installInstructionsRecord,
  instructionsRecordForSave,
  instructionsRecordOf,
  instructionsRecordVersion,
  markInstructionsBuilt,
  rememberInstructionsRecord,
  resetInstructionsRecordForTests,
  subscribeInstructionsRecord,
} from './instructionsRecordStore';
import type { FoldDraftOutcome } from './runInstructions';
import { readPlan } from './readPlan';
import { kabutoPlanJson } from './fixtures/planFixtures';

const BUILD = { planVersion: 1, toolVersion: '1.0', engineVersion: 3, moveSearch: true };
const DRAFT: FoldDraftOutcome = { refused: { step: 0, reason: 'none' } };

function record(cpRevision = 'rev-1'): InstructionsRecord {
  return recordOf({ plan: readPlan(kabutoPlanJson()), foldDraft: DRAFT }, cpRevision, BUILD);
}

afterEach(() => resetInstructionsRecordForTests());

describe('the record store', () => {
  it('shows a record only to the document it was made for', () => {
    rememberInstructionsRecord(7, record());
    expect(instructionsRecordOf(7)).not.toBeNull();
    expect(instructionsRecordOf(8)).toBeNull();
    expect(instructionsRecordForSave(8)).toBeNull();
  });

  it('is replaced by the record of a document opened after it', () => {
    rememberInstructionsRecord(7, record());
    installInstructionsRecord(null, 8);
    expect(instructionsRecordOf(7)).toBeNull();
    expect(instructionsRecordOf(8)).toBeNull();
  });

  it('installs the record a file holds, for that load alone', () => {
    const artifact = encodeInstructionsRecord(record('rev-9'));
    installInstructionsRecord(artifact, 3);
    expect(instructionsRecordOf(3)?.cpRevision).toBe('rev-9');
    expect(instructionsRecordOf(4)).toBeNull();
  });

  it('drops a record it cannot read, and opens with none', () => {
    const artifact = encodeInstructionsRecord(record());
    const broken = { ...artifact, plan: { ...(artifact.plan as object), version: 99 } };
    installInstructionsRecord(broken, 3);
    expect(instructionsRecordOf(3)).toBeNull();
  });

  it('writes back what it holds, and reads the same record from it', () => {
    rememberInstructionsRecord(5, record('rev-5'));
    const saved = instructionsRecordForSave(5);
    expect(saved).toEqual(encodeInstructionsRecord(record('rev-5')));
    installInstructionsRecord(saved, 6);
    expect(instructionsRecordOf(6)?.cpRevision).toBe('rev-5');
  });

  it('notes an output built, in the document it was built for only', () => {
    rememberInstructionsRecord(5, record());
    markInstructionsBuilt(9, { kind: 'cards', at: 1 });
    expect(instructionsRecordOf(5)?.built).toEqual([]);
    markInstructionsBuilt(5, { kind: 'cards', at: 2 });
    expect(instructionsRecordOf(5)?.built).toEqual([{ kind: 'cards', at: 2 }]);
  });

  it('tells a subscriber when the record can have changed', () => {
    const listener = vi.fn();
    const stop = subscribeInstructionsRecord(listener);
    const before = instructionsRecordVersion();
    rememberInstructionsRecord(1, record());
    expect(listener).toHaveBeenCalledTimes(1);
    expect(instructionsRecordVersion()).toBeGreaterThan(before);
    stop();
    rememberInstructionsRecord(1, record());
    expect(listener).toHaveBeenCalledTimes(1);
  });
});

describe('freshness', () => {
  it('is fresh when the pattern and the build are the ones the record was made with', () => {
    expect(instructionsFreshness(record('rev-1'), 'rev-1', BUILD)).toBe('fresh');
  });

  it('says the pattern changed before it says the engine did', () => {
    expect(
      instructionsFreshness(record('rev-1'), 'rev-2', { engineVersion: 4, toolVersion: '2.0' })
    ).toBe('pattern-changed');
  });

  it('says the engine changed when the pattern did not', () => {
    expect(
      instructionsFreshness(record('rev-1'), 'rev-1', { engineVersion: 4, toolVersion: '1.0' })
    ).toBe('engine-changed');
    expect(
      instructionsFreshness(record('rev-1'), 'rev-1', { engineVersion: 3, toolVersion: '1.1' })
    ).toBe('engine-changed');
  });
});
