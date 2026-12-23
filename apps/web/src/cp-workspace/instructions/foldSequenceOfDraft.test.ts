import { describe, expect, it } from 'vitest';
import { precreaseAt, sequentialIds, valleyAt } from '../../fold/document/foldSequence.fixtures';
import { writeFoldOp } from '../../fold/document/foldSequenceFile';
import { foldSequenceOfDraft } from './foldSequenceOfDraft';
import type { FoldDraft } from './planTypes';

const SQUARE = { shape: { kind: 'square' }, startSide: 'front' } as const;

const draft: FoldDraft = {
  paper: SQUARE,
  steps: [
    { planStep: 0, op: writeFoldOp(precreaseAt(0.5)) as FoldDraft['steps'][number]['op'] },
    { planStep: 3, op: writeFoldOp(valleyAt(0.25)) as FoldDraft['steps'][number]['op'] },
  ],
};

describe('foldSequenceOfDraft', () => {
  it('chains the draft’s steps from the flat sheet, in order', () => {
    const made = foldSequenceOfDraft(draft, 'Instructions', sequentialIds());
    expect(made.status).toBe('ok');
    if (made.status !== 'ok') return;
    const { document } = made.sequence;
    expect(document.title).toBe('Instructions');
    expect(document.steps.map((s) => s.parent)).toEqual([null, document.steps[0]!.id]);
    expect(document.steps.map((s) => s.op?.kind)).toEqual(['precrease', 'valley']);
    expect(made.stepIds).toEqual(document.steps.map((s) => s.id));
    expect(made.sequence.readOnlyRaw).toBeNull();
  });

  it('folds on the paper the draft was replayed on, from its side', () => {
    const triangle = {
      kind: 'polygon',
      points: [
        [0, 0],
        [1, 0],
        [0.5, 0.8],
      ],
    };
    const made = foldSequenceOfDraft(
      { ...draft, paper: { shape: triangle, startSide: 'back' } },
      ''
    );
    if (made.status !== 'ok') throw new Error('expected a sequence');
    expect(made.sequence.document.paper).toEqual({ shape: triangle, startSide: 'back' });
    const square = foldSequenceOfDraft(draft, '');
    if (square.status !== 'ok') throw new Error('expected a sequence');
    expect(square.sequence.document.paper).toEqual(SQUARE);
  });

  it('keeps a step’s choices, so it replays as the draft did', () => {
    const pocket = [
      [0.1, 0.1],
      [0.2, 0.3],
    ];
    const made = foldSequenceOfDraft(
      { ...draft, steps: [draft.steps[0]!, { ...draft.steps[1]!, choices: { pocket } }] },
      ''
    );
    if (made.status !== 'ok') throw new Error('expected a sequence');
    const [first, second] = made.sequence.document.steps;
    expect(first).not.toHaveProperty('choices');
    expect(second).toHaveProperty('choices', { pocket });
  });

  it('refuses a draft with an op this build cannot read, naming its plan step', () => {
    const bad: FoldDraft = {
      paper: SQUARE,
      steps: [draft.steps[0]!, { planStep: 7, op: { kind: 'unheard-of-fold' } }],
    };
    expect(foldSequenceOfDraft(bad, '')).toEqual({ status: 'unreadable', step: 7 });
  });
});
