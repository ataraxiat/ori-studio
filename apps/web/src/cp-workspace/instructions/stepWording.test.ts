import { describe, expect, it } from 'vitest';
import {
  approximateLabel,
  oneDecimal,
  partName,
  planNumbering,
  pointLetterName,
} from './stepWording';

describe('oneDecimal', () => {
  // Each pair is what Rust's `format!("{:.1}", value)` printed on this machine.
  it.each([
    [0.25, '0.2'],
    [0.75, '0.8'],
    [1.25, '1.2'],
    [3.25, '3.2'],
    [12.75, '12.8'],
    [0.35, '0.3'],
    [0.45, '0.5'],
    [0.05, '0.1'],
    [2.5, '2.5'],
  ])('writes %s as %s', (value, written) => {
    expect(oneDecimal(value)).toBe(written);
  });
});

describe('step words', () => {
  it('words the approximate label as the sequencer does', () => {
    expect(approximateLabel(3.25)).toBe("Approximate: about 3.2% of the paper's side off");
  });

  it('letters points A to Z, then A2', () => {
    expect([0, 25, 26, 27].map(pointLetterName)).toEqual(['A', 'Z', 'A2', 'B2']);
  });

  it('names parts as a sentence does', () => {
    expect(partName({ kind: 'corner', corner: 'sw', at: [0, 0] }, planNumbering)).toBe(
      'the bottom-left corner'
    );
    expect(
      partName(
        {
          kind: 'crease',
          made_by: 3,
          segment: [
            [0, 0],
            [1, 1],
          ],
        },
        planNumbering
      )
    ).toBe('the crease from step 3');
    expect(
      partName(
        {
          kind: 'edge',
          side: null,
          segment: [
            [0, 0],
            [1, 0],
          ],
        },
        planNumbering
      )
    ).toBe('the edge');
  });
});
