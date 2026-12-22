import { describe, expect, it } from 'vitest';
import { precreaseAt, sequentialIds, valleyAt } from '../../fold/document/foldSequence.fixtures';
import { writeFoldOp } from '../../fold/document/foldSequenceFile';
import { foldSequenceOfDraft } from './foldSequenceOfDraft';
import type { FoldDraft } from './planTypes';

const draft: FoldDraft = {
  steps: [
    { planStep: 0, op: writeFoldOp(precreaseAt(0.5)) as FoldDraft['steps'][number]['op'] },
    { planStep: 3, op: writeFoldOp(valleyAt(0.25)) as FoldDraft['steps'][number]['op'] },
  ],
};

describe('foldSequenceOfDraft', () => {
  it('chains the draft’s steps from the flat sheet, in order', () => {
    const made = foldSequenceOfDraft(
      { start: 'front', creasing: null },
      draft,
      'Instructions',
      sequentialIds()
    );
    expect(made.status).toBe('ok');
    if (made.status !== 'ok') return;
    const { document } = made.sequence;
    expect(document.title).toBe('Instructions');
    expect(document.steps.map((s) => s.parent)).toEqual([null, document.steps[0]!.id]);
    expect(document.steps.map((s) => s.op?.kind)).toEqual(['precrease', 'valley']);
    expect(made.stepIds).toEqual(document.steps.map((s) => s.id));
    expect(made.sequence.readOnlyRaw).toBeNull();
  });

  it('starts the sheet on the side the plan starts on', () => {
    const made = foldSequenceOfDraft({ start: 'back', creasing: null }, draft, '');
    if (made.status !== 'ok') throw new Error('expected a sequence');
    expect(made.sequence.document.paper.startSide).toBe('back');
  });

  it('folds a rectangle sheet on a rectangle, and a square on a square', () => {
    const rectangle = foldSequenceOfDraft(
      {
        start: 'front',
        creasing: {
          sheet: { width: 1, height: 0.5 },
          steps: [],
          marks: [],
          free: [],
          off_sheet: [],
        },
      },
      draft,
      ''
    );
    if (rectangle.status !== 'ok') throw new Error('expected a sequence');
    expect(rectangle.sequence.document.paper.shape).toEqual({
      kind: 'rectangle',
      aspect: [1, 0.5],
    });
    const square = foldSequenceOfDraft(
      {
        start: 'front',
        creasing: { sheet: { width: 1, height: 1 }, steps: [], marks: [], free: [], off_sheet: [] },
      },
      draft,
      ''
    );
    if (square.status !== 'ok') throw new Error('expected a sequence');
    expect(square.sequence.document.paper.shape).toEqual({ kind: 'square' });
  });

  it('refuses a draft with an op this build cannot read, naming its plan step', () => {
    const bad: FoldDraft = {
      steps: [draft.steps[0]!, { planStep: 7, op: { kind: 'unheard-of-fold' } }],
    };
    expect(foldSequenceOfDraft({ start: 'front', creasing: null }, bad, '')).toEqual({
      status: 'unreadable',
      step: 7,
    });
  });
});
