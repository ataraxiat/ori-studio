import { describe, expect, it } from 'vitest';
import { continueBlocks } from './continueGate';
import { problemEntries, steppedProblem } from './problemStepping';
import type { OristudioCpDiagnosticEntry } from '../../engine/oristudioCpTypes';
import { reviewIsLive } from './importReviewStore';

describe('Continue', () => {
  it('is open for a checked pattern with no errors and nothing unassigned', () => {
    expect(continueBlocks({ checked: true, errorCount: 0, unassignedCount: 0 })).toEqual([]);
  });

  it('is blocked, with the reason, while a crease is unassigned', () => {
    expect(continueBlocks({ checked: true, errorCount: 0, unassignedCount: 3 })).toEqual([
      { kind: 'unassigned', count: 3 },
    ]);
  });

  it('is blocked, with the count, while the pattern cannot fold flat', () => {
    expect(continueBlocks({ checked: true, errorCount: 2, unassignedCount: 0 })).toEqual([
      { kind: 'not-flat-foldable', count: 2 },
    ]);
  });

  it('names both reasons when both hold, and waits on a check that has not answered', () => {
    expect(
      continueBlocks({ checked: true, errorCount: 1, unassignedCount: 1 }).map((b) => b.kind)
    ).toEqual(['unassigned', 'not-flat-foldable']);
    expect(continueBlocks({ checked: false, errorCount: 0, unassignedCount: 0 })).toEqual([
      { kind: 'checking' },
    ]);
  });
});

const entry = (id: string, severity: string, rule = 'kawasaki'): OristudioCpDiagnosticEntry =>
  ({ id, severity, rule, message: '' }) as unknown as OristudioCpDiagnosticEntry;

describe('stepping through problems', () => {
  const entries = [entry('a', 'error'), entry('i', 'info', 'undecided'), entry('b', 'warning')];
  const problems = problemEntries(entries);

  it('steps over errors and warnings only', () => {
    expect(problems.map((p) => p.id)).toEqual(['a', 'b']);
  });

  it('goes forward and back from the active problem, wrapping at the ends', () => {
    expect(steppedProblem(problems, 'a', 1)?.id).toBe('b');
    expect(steppedProblem(problems, 'b', 1)?.id).toBe('a');
    expect(steppedProblem(problems, 'a', -1)?.id).toBe('b');
  });

  it('starts at the first problem going forward and the last going back, with none active', () => {
    expect(steppedProblem(problems, null, 1)?.id).toBe('a');
    expect(steppedProblem(problems, null, -1)?.id).toBe('b');
    expect(steppedProblem([], null, 1)).toBeNull();
  });
});

describe('a review', () => {
  it('lasts while the document it began on is the one open', () => {
    const review = { sourceName: 'x.pdf', underlayId: null, loadSerial: 4 };
    expect(reviewIsLive(review, 4)).toBe(true);
    expect(reviewIsLive(review, 5)).toBe(false);
    expect(reviewIsLive(review, null)).toBe(false);
    expect(reviewIsLive(null, 4)).toBe(false);
  });
});
