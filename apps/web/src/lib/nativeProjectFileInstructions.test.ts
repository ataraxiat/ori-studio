import { describe, expect, it } from 'vitest';
import type { OristudioCpDocumentSnapshot } from '../engine/oristudioCpTypes';
import {
  decodeInstructionsRecord,
  encodeInstructionsRecord,
  recordOf,
  type InstructionsArtifactV1,
} from '../cp-workspace/instructions/instructionsRecord';
import type { FoldDraftOutcome } from '../cp-workspace/instructions/runInstructions';
import { readPlan } from '../cp-workspace/instructions/readPlan';
import { kabutoPlanJson } from '../cp-workspace/instructions/fixtures/planFixtures';
import {
  createNativeCreasePatternProjectFile,
  NATIVE_PROJECT_READER_VERSION,
  parseNativeProjectFile,
  serializeNativeProjectFile,
} from './nativeProjectFile';
import {
  DEFAULT_ORISTUDIO_CP_VIEWPORT_OPTIONS,
  emptyOristudioCpSelection,
} from './creasePatternViewport';
import { importedCpLineage } from './oristudioCpLineage';

const now = new Date('2026-05-26T12:00:00.000Z');

function cpDocument(): OristudioCpDocumentSnapshot {
  return {
    title: 'Square CP',
    crease_pattern: {
      line_segments: [],
      circles: [],
      points: [],
      aux_line_segments: [],
      texts: [],
      grid: {
        interval_grid_size: 4,
        grid_size: 8,
        grid_xa: 1,
        grid_xb: 0,
        grid_xc: 1,
        grid_ya: 1,
        grid_yb: 0,
        grid_yc: 1,
        grid_angle: 90,
        base_state: 'WithinPaper',
        vertical_scale_position: 0,
        horizontal_scale_position: 0,
        draw_diagonal_gridlines: false,
      },
    },
    operation_frame: {
      active: false,
      points: [
        { x: 0, y: 0 },
        { x: 1, y: 0 },
        { x: 1, y: 1 },
        { x: 0, y: 1 },
      ],
    },
    metadata: {},
  };
}

function artifact(): InstructionsArtifactV1 {
  const foldDraft: FoldDraftOutcome = { refused: { step: 4, reason: 'a fold it cannot draw' } };
  const record = recordOf({ plan: readPlan(kabutoPlanJson()), foldDraft }, 'rev-7', {
    planVersion: 1,
    toolVersion: '1.0',
    engineVersion: 3,
    moveSearch: true,
  });
  return encodeInstructionsRecord({ ...record, built: [{ kind: 'cards', at: 12 }] });
}

function fileWith(instructionsArtifact?: InstructionsArtifactV1 | null) {
  return createNativeCreasePatternProjectFile({
    title: 'Kabuto',
    filename: 'kabuto.osf',
    path: null,
    document: cpDocument(),
    source: null,
    foldProjection: null,
    foldArtifacts: null,
    creaseColorMode: 'mvf',
    selection: emptyOristudioCpSelection(),
    viewport: DEFAULT_ORISTUDIO_CP_VIEWPORT_OPTIONS,
    foldedFigures: [],
    activeFoldedFigureId: null,
    lineage: importedCpLineage(),
    instructionsArtifact,
    appVersion: '0.0.0',
    now,
  });
}

describe('artifacts.instructions in the project file', () => {
  it('round-trips the record, and it reads back as the same plan', () => {
    const written = artifact();
    const parsed = parseNativeProjectFile(serializeNativeProjectFile(fileWith(written)));
    expect(parsed.artifacts.instructions?.documentId).toBe('crease-pattern');
    expect(parsed.artifacts.instructions?.value).toEqual(written);

    const record = decodeInstructionsRecord(parsed.artifacts.instructions?.value);
    expect(record).not.toBeNull();
    expect(record!.plan.steps).toHaveLength(readPlan(kabutoPlanJson()).steps.length);
    expect(record!.cpRevision).toBe('rev-7');
    expect(record!.foldDraft).toEqual({ refused: { step: 4, reason: 'a fold it cannot draw' } });
    expect(record!.built).toEqual([{ kind: 'cards', at: 12 }]);
  });

  it('leaves a project that has none exactly as it was', () => {
    const text = serializeNativeProjectFile(fileWith(null));
    expect(text).not.toContain('instructions');
    expect(parseNativeProjectFile(text).artifacts.instructions).toBeUndefined();
    expect(serializeNativeProjectFile(fileWith(undefined))).toBe(text);
  });

  it('opens a project from before it existed', () => {
    const text = serializeNativeProjectFile(fileWith(null));
    const stripped = JSON.parse(text) as { artifacts: Record<string, unknown> };
    delete stripped.artifacts.instructions;
    const parsed = parseNativeProjectFile(JSON.stringify(stripped));
    expect(parsed.artifacts.instructions).toBeUndefined();
  });

  it('does not ask for a newer reader, so an older build opens the file and drops the record', () => {
    const file = fileWith(artifact());
    expect(file.minimumReaderSchemaVersion).toBeLessThanOrEqual(NATIVE_PROJECT_READER_VERSION);
    expect(file.minimumReaderSchemaVersion).toBe(fileWith(null).minimumReaderSchemaVersion);
  });

  it('drops a record of a version it cannot read, and still opens the project', () => {
    const file = JSON.parse(serializeNativeProjectFile(fileWith(artifact())));
    file.artifacts.instructions.value.v = 2;
    const parsed = parseNativeProjectFile(JSON.stringify(file));
    expect(parsed.artifacts.instructions).toBeUndefined();
    expect(parsed.workspace.creasePattern).not.toBeNull();
  });

  it('opens a project whose plan is broken, and the broken record is lost rather than shown', () => {
    const file = JSON.parse(serializeNativeProjectFile(fileWith(artifact())));
    file.artifacts.instructions.value.plan.steps[0].proof = 'guidance';
    const parsed = parseNativeProjectFile(JSON.stringify(file));
    expect(parsed.workspace.creasePattern).not.toBeNull();
    expect(decodeInstructionsRecord(parsed.artifacts.instructions?.value)).toBeNull();
  });

  it('drops a record that names no document', () => {
    const file = JSON.parse(serializeNativeProjectFile(fileWith(artifact())));
    delete file.artifacts.instructions.documentId;
    expect(parseNativeProjectFile(JSON.stringify(file)).artifacts.instructions).toBeUndefined();
  });
});
