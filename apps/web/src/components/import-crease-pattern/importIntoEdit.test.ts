import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { CleanSegment } from '../../cp-workspace/vector-import/cleanUp';
import { underlayFrame } from '../../cp-workspace/vector-import/underlayFrame';

const mocks = vi.hoisted(() => {
  const calls: string[] = [];
  const annotations: unknown[] = [];
  const state = {
    oristudioCpAnnotations: annotations,
    oristudioCpError: null as string | null,
    ensureEditCreasePattern: vi.fn(async () => void calls.push('ensure')),
    importAddOristudioCpText: vi.fn(async (payload: Record<string, unknown>) => {
      calls.push(`import ${String(payload.label)}`);
      return true;
    }),
    addAnnotation: vi.fn((a: { id: string }) => void calls.push(`add ${a.id}`)),
    removeAnnotation: vi.fn(),
    recordAnnotationHistory: vi.fn(
      (_p: unknown, label: string) => void calls.push(`record ${label}`)
    ),
    oristudioCpDocument: { loadSerial: 3 },
  };
  return { calls, state, placement: { bounds: { minX: -200, minY: -200, maxX: 200, maxY: 200 } } };
});

vi.mock('../../store/workspaceStore', () => ({
  useWorkspaceStore: Object.assign(() => mocks.state, { getState: () => mocks.state }),
}));
vi.mock('../../store/workspaceStore/oristudioCpRuntime', () => ({
  lastOristudioCpImportAddPlacement: () => mocks.placement,
}));
vi.mock('../../store/layoutStore', () => ({
  useLayoutStore: {
    getState: () => ({ activateWorkspace: (id: string) => mocks.calls.push(`show ${id}`) }),
  },
}));
vi.mock('../../cp-workspace/renderer/cpCameraRegistry', () => ({ cpCamera: () => null }));

const { importIntoEdit, underlayPlacement } = await import('./importIntoEdit');
const { useImportReviewStore } = await import('../../cp-workspace/import-review/importReviewStore');

const segments: CleanSegment[] = [
  { a: [0, 0], b: [1, 0], meaning: 'border' },
  { a: [1, 0], b: [1, 1], meaning: 'border' },
  { a: [1, 1], b: [0, 1], meaning: 'border' },
  { a: [0, 1], b: [0, 0], meaning: 'border' },
  { a: [0, 0], b: [1, 1], meaning: 'unassigned' },
];
const frame = underlayFrame([1, 0, 0, 1, 0, 0], { width: 1, height: 1 }, { margin: 0.1 });
const request = {
  segments,
  picture: { src: 'data:image/jpeg;base64,AA', width: frame.width, height: frame.height },
  frame,
  filename: 'x.fold',
  sourceName: 'x.pdf',
  label: 'Import crease pattern',
  failure: 'failed',
};

describe('importIntoEdit', () => {
  beforeEach(() => {
    mocks.calls.length = 0;
    mocks.state.oristudioCpError = null;
    mocks.state.importAddOristudioCpText.mockClear();
    useImportReviewStore.getState().end();
  });

  it('adds the creases unassigned-as-they-are, then the picture, as two history steps, then starts the review', async () => {
    await importIntoEdit(request);
    expect(mocks.calls[0]).toBe('ensure');
    expect(mocks.calls[1]).toBe('import Import crease pattern');
    expect(mocks.calls[2]).toMatch(/^add image-/);
    expect(mocks.calls[3]).toBe('record Import crease pattern');
    expect(mocks.calls[4]).toBe('show edit');
    const payload = mocks.state.importAddOristudioCpText.mock.calls[0][0];
    expect(payload).toMatchObject({
      format: 'fold',
      filename: 'x.fold',
      unassignedAsAuxiliary: false,
    });
    expect(JSON.parse(String(payload.text)).edges_assignment).toContain('U');
    const review = useImportReviewStore.getState().review;
    expect(review).toMatchObject({ sourceName: 'x.pdf', loadSerial: 3 });
    expect(review?.underlayId).toMatch(/^image-/);
  });

  it('puts the picture on the 400-unit paper with its margin around it', () => {
    const box = underlayPlacement(segments, mocks.placement.bounds, frame)!;
    expect(box.center.x).toBeCloseTo(0, 9);
    expect(box.center.y).toBeCloseTo(0, 9);
    expect(box.width).toBeCloseTo(400 * 1.2, 9);
    expect(box.height).toBeCloseTo(400 * 1.2, 9);
  });

  it('reports the kernel’s reason, and starts no review, when the pattern is refused', async () => {
    mocks.state.importAddOristudioCpText.mockResolvedValueOnce(false);
    mocks.state.oristudioCpError = 'bad fold';
    await expect(importIntoEdit(request)).rejects.toThrow('bad fold');
    expect(useImportReviewStore.getState().review).toBeNull();
    expect(mocks.calls.some((c) => c.startsWith('add '))).toBe(false);
  });
});
