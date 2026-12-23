import { afterEach, describe, expect, it } from 'vitest';
import {
  decodeInstructionsRecord,
  encodeInstructionsRecord,
  instructionsFreshness,
  recordOf,
  type InstructionsRecord,
} from './instructionsRecord';
import {
  installInstructionsRecord,
  instructionsRecordForSave,
  instructionsRecordOf,
  markInstructionsBuilt,
  rememberInstructionsRecord,
  resetInstructionsRecordForTests,
} from './instructionsRecordStore';
import { readPlan } from './readPlan';
import { kabutoPlanJson } from './fixtures/planFixtures';

const BUILD = { planVersion: 1, toolVersion: '0.14.0', engineVersion: 10, moveSearch: true };

function kabutoRecord(): InstructionsRecord {
  return recordOf(
    {
      plan: readPlan(kabutoPlanJson()),
      foldDraft: {
        paper: { shape: { kind: 'square' }, startSide: 'front' },
        steps: [{ planStep: 2, op: { kind: 'valley' } }],
      },
    },
    'rev-1',
    BUILD
  );
}

describe('instructionsFreshness', () => {
  const record = kabutoRecord();

  it('is fresh for the same pattern and the same build', () => {
    expect(instructionsFreshness(record, 'rev-1', BUILD)).toBe('fresh');
  });

  it('says the pattern changed when the revision differs', () => {
    expect(instructionsFreshness(record, 'rev-2', BUILD)).toBe('pattern-changed');
  });

  it('says the engine changed when the engine version differs', () => {
    expect(instructionsFreshness(record, 'rev-1', { ...BUILD, engineVersion: 11 })).toBe(
      'engine-changed'
    );
  });

  it('says the engine changed when the tool version differs', () => {
    expect(instructionsFreshness(record, 'rev-1', { ...BUILD, toolVersion: '0.15.0' })).toBe(
      'engine-changed'
    );
  });

  it('puts a changed pattern before a changed engine', () => {
    expect(instructionsFreshness(record, 'rev-2', { ...BUILD, engineVersion: 11 })).toBe(
      'pattern-changed'
    );
  });

  it('does not call a plan out of date for a build that only differs in move search', () => {
    const withoutMoveSearch = { ...BUILD, moveSearch: false };
    expect(instructionsFreshness(record, 'rev-1', withoutMoveSearch)).toBe('fresh');
  });
});

describe('the record in a project file', () => {
  it('round-trips through JSON', () => {
    const record = {
      ...kabutoRecord(),
      built: [{ kind: 'fold-sequence' as const, sequenceId: 'fold-1', at: 5 }],
    };
    const stored = JSON.parse(JSON.stringify(encodeInstructionsRecord(record)));
    expect(decodeInstructionsRecord(stored)).toEqual(record);
  });

  it('keeps a refused Fold draft with its step and reason', () => {
    const record = {
      ...kabutoRecord(),
      foldDraft: { refused: { step: 4, reason: 'the fold landed differently' } },
    };
    const stored = JSON.parse(JSON.stringify(encodeInstructionsRecord(record)));
    expect(decodeInstructionsRecord(stored)?.foldDraft).toEqual(record.foldDraft);
  });

  it('drops what a build cannot read rather than failing', () => {
    const stored = JSON.parse(JSON.stringify(encodeInstructionsRecord(kabutoRecord())));
    expect(decodeInstructionsRecord({ ...stored, v: 2 })).toBeNull();
    expect(decodeInstructionsRecord({ ...stored, cpRevision: 7 })).toBeNull();
    expect(
      decodeInstructionsRecord({ ...stored, plan: { ...stored.plan, status: 'done' } })
    ).toBeNull();
    expect(decodeInstructionsRecord('nope')).toBeNull();
  });
});

describe('the record store', () => {
  afterEach(resetInstructionsRecordForTests);

  it('answers only to the document it was made for', () => {
    rememberInstructionsRecord(3, kabutoRecord());
    expect(instructionsRecordOf(3)?.cpRevision).toBe('rev-1');
    expect(instructionsRecordOf(4)).toBeNull();
    expect(instructionsRecordForSave(4)).toBeNull();
  });

  it('is replaced by a file that holds none', () => {
    rememberInstructionsRecord(3, kabutoRecord());
    installInstructionsRecord(null, 4);
    expect(instructionsRecordOf(3)).toBeNull();
    expect(instructionsRecordOf(4)).toBeNull();
  });

  it('installs the record a file holds and writes it back', () => {
    const stored = JSON.parse(JSON.stringify(encodeInstructionsRecord(kabutoRecord())));
    installInstructionsRecord(stored, 9);
    expect(instructionsRecordOf(9)?.plan.status).toBe('move_by_move');
    expect(instructionsRecordForSave(9)).toEqual(stored);
  });

  it('notes what was built, in the document it was built for only', () => {
    rememberInstructionsRecord(3, kabutoRecord());
    markInstructionsBuilt(8, { kind: 'cards', at: 1 });
    expect(instructionsRecordOf(3)?.built).toEqual([]);
    markInstructionsBuilt(3, { kind: 'cards', at: 1 });
    expect(instructionsRecordOf(3)?.built).toEqual([{ kind: 'cards', at: 1 }]);
  });
});
