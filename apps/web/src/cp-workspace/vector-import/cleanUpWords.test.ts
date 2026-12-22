import { describe, expect, it } from 'vitest';
import { cleanUpSentences, paperShare } from './cleanUpWords';
import { cleanUp, type MeaningStroke } from './cleanUp';
import type { Corners } from './geometry';

const t = ((_key: string, a?: unknown, b?: unknown) => {
  const options = (typeof a === 'string' ? b : a) as Record<string, unknown> | undefined;
  const text = String(
    typeof a === 'string'
      ? a
      : Number(options?.count) === 1
        ? options?.defaultValue_one
        : (options?.defaultValue_other ?? options?.defaultValue)
  );
  return text.replace(/\{\{(\w+)\}\}/g, (_, name) => String(options?.[name]));
}) as unknown as Parameters<typeof cleanUpSentences>[0];

const box: Corners = [
  [0, 0],
  [100, 0],
  [100, 100],
  [0, 100],
];
const edge = (a: [number, number], b: [number, number]): MeaningStroke => ({
  a,
  b,
  meaning: 'border',
});

describe('the clean-up in words', () => {
  it('states the share of the paper a movement is, with enough digits to be honest', () => {
    expect(paperShare(0)).toBe('0');
    expect(paperShare(0.0012)).toBe('0.12');
    expect(paperShare(0.034)).toBe('3.4');
    expect(paperShare(0.00001)).toBe('<0.01');
  });

  it('says what was counted, and that no point moved when none did', () => {
    const result = cleanUp(
      [
        edge([0, 0], [100, 0]),
        edge([100, 0], [100, 100]),
        edge([100, 100], [0, 100]),
        edge([0, 100], [0, 0]),
        { a: [0, 0], b: [100, 100], meaning: 'mountain' },
        { a: [0, 100], b: [100, 0], meaning: 'valley' },
      ],
      box
    );
    const sentences = cleanUpSentences(t, result.report);
    expect(sentences[0]).toBe('Read 6 lines (0 set aside as ignored).');
    expect(sentences).toContain('Split lines at 1 crossing or junction.');
    expect(sentences.at(-1)).toBe('No point was moved.');
  });

  it('names the largest movement when points were joined', () => {
    const result = cleanUp(
      [
        edge([0, 0], [100, 0]),
        edge([100.2, 0.1], [100, 100]),
        edge([100, 100], [0, 100]),
        edge([0, 100], [0, 0]),
      ],
      box
    );
    expect(result.report.endpointsJoined).toBeGreaterThan(0);
    expect(cleanUpSentences(t, result.report).at(-1)).toMatch(
      /^The largest point movement is [\d.]+% of the paper’s longer side\.$/
    );
  });
});
