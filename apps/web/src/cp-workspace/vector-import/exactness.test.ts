import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import type { CleanSegment } from './cleanUp';
import { snapSegments, verdictOf } from './exactness';
import type { PrecreaseComponent } from '../references/sheetFrames';

const identity = [1, 0, 0, 1, 0, 0] as [number, number, number, number, number, number];

/** A sheet whose model space is its unit frame, with one snapped line per entry. */
function component(
  lines: { n: [number, number]; d: number; segments: number[] }[],
  exactClass: 'snappable' | 'exact' | 'off_lattice' = 'snappable'
): PrecreaseComponent {
  return {
    affines: {
      model_to_unit: identity,
      unit_to_model: identity,
      model_to_rf: identity,
      rf_to_model: identity,
    },
    exactness: {
      class: exactClass,
      off_lattice_lines: 2,
      snapped: {
        lines: lines.map((l) => ({ line: { n: l.n, d: l.d }, segment_indices: l.segments })),
      },
    },
  } as unknown as PrecreaseComponent;
}

const seg = (
  a: [number, number],
  b: [number, number],
  meaning: CleanSegment['meaning'] = 'mountain'
): CleanSegment => ({ a, b, meaning });

describe('snapSegments', () => {
  // Two creases that should meet at (0.5, 0.5) on the lines x = 0.5 and y = 0.5, drawn off.
  const drawn = [seg([0.504, 0], [0.504, 0.502]), seg([0, 0.502], [0.504, 0.502])];
  const lines = component([
    { n: [1, 0], d: 0.5, segments: [0] },
    { n: [0, 1], d: 0.5, segments: [1] },
  ]);

  it('moves a corner to where the snapped lines cross, and reports the farthest move', () => {
    const snap = snapSegments(drawn, lines)!;
    expect(snap.segments[0].b[0]).toBeCloseTo(0.5, 12);
    expect(snap.segments[0].b[1]).toBeCloseTo(0.5, 12);
    expect(snap.segments[1].b).toEqual(snap.segments[0].b);
    expect(snap.segments[0].a[0]).toBeCloseTo(0.5, 12);
    expect(snap.segments[0].a[1]).toBeCloseTo(0, 12);
    expect(snap.largestMove).toBeCloseTo(Math.hypot(0.004, 0.002), 9);
  });

  it('does not touch the segments it was given', () => {
    const before = JSON.stringify(drawn);
    snapSegments(drawn, lines);
    expect(JSON.stringify(drawn)).toBe(before);
  });

  it('drops a segment that collapses to a point and a duplicate of another', () => {
    const merged = snapSegments(
      [seg([0.5, 0], [0.5, 0.4]), seg([0.502, 0], [0.502, 0.4]), seg([0.1, 0.1], [0.1, 0.1])],
      component([{ n: [1, 0], d: 0.5, segments: [0, 1] }])
    )!;
    expect(merged.segments).toHaveLength(1);
  });
});

describe('verdictOf', () => {
  it('reads the three classes, and offers the snap only for a snappable sheet', () => {
    const drawn = [seg([0.504, 0], [0.504, 1])];
    const snappable = verdictOf(drawn, component([{ n: [1, 0], d: 0.5, segments: [0] }]));
    expect(snappable.kind).toBe('snappable');
    if (snappable.kind === 'snappable') expect(snappable.largestMove).toBeCloseTo(0.004, 9);
    expect(verdictOf(drawn, component([], 'exact'))).toEqual({ kind: 'exact' });
    expect(verdictOf(drawn, component([], 'off_lattice'))).toEqual({
      kind: 'off-lattice',
      lines: 2,
    });
    expect(verdictOf(drawn, undefined)).toEqual({ kind: 'unchecked' });
  });
});

const WASM = join(
  import.meta.dirname,
  '../../generated/oristudio-precrease-wasm/oristudio_precrease_wasm_bg.wasm'
);

describe.skipIf(!existsSync(WASM))('the bridge’s own verdict on drawn lines', () => {
  it('calls a clean pattern exact, a jittered one snappable, and the snap lands on the grid', async () => {
    const init = await import('../../generated/oristudio-precrease-wasm/oristudio_precrease_wasm');
    await init.default({ module_or_path: readFileSync(WASM) });
    const analyse = (segments: CleanSegment[]) => {
      const flat = new Float64Array(segments.length * 4);
      segments.forEach((s, i) => flat.set([...s.a, ...s.b], i * 4));
      const code = { border: 0, mountain: 1, valley: 2, auxiliary: 3, unassigned: -1 } as const;
      const analysis = init.sheet_component(
        0,
        Float64Array.of(0, 0, 1, 0, 1, 1, 0, 1),
        flat,
        Int32Array.from(segments, (s) => code[s.meaning]),
        Uint32Array.from(segments, (_, i) => i)
      ) as { components: PrecreaseComponent[] };
      return verdictOf(segments, analysis.components[0]);
    };
    const edge: CleanSegment[] = [
      seg([0, 0], [1, 0], 'border'),
      seg([1, 0], [1, 1], 'border'),
      seg([1, 1], [0, 1], 'border'),
      seg([0, 1], [0, 0], 'border'),
    ];
    const clean = [...edge, seg([0.5, 0], [0.5, 1]), seg([0, 0.5], [1, 0.5], 'valley')];
    expect(analyse(clean)).toEqual({ kind: 'exact' });

    const jittered = [...edge, seg([0.5, 0], [0.5, 1]), seg([0, 0.5004], [1, 0.4996], 'valley')];
    const verdict = analyse(jittered);
    expect(verdict.kind).toBe('snappable');
    if (verdict.kind !== 'snappable') return;
    expect(verdict.largestMove).toBeGreaterThan(0);
    expect(verdict.largestMove).toBeLessThan(0.002);
    const valley = verdict.segments.find((s) => s.meaning === 'valley')!;
    expect(valley.a[1]).toBeCloseTo(0.5, 9);
    expect(valley.b[1]).toBeCloseTo(0.5, 9);
  });
});
