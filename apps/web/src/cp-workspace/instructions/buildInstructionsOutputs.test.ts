import { describe, expect, it } from 'vitest';
import type { SentDiagramEntry } from '../../diagram/document/diagramDocument';
import { valleyAt } from '../../fold/document/foldSequence.fixtures';
import { writeFoldOp } from '../../fold/document/foldSequenceFile';
import {
  buildCards,
  buildDiagram,
  buildFoldSequence,
  type CapturedFoldStep,
  type OutputDeps,
} from './buildInstructionsOutputs';
import { recordOf, type InstructionsRecord } from './instructionsRecord';
import type { FoldDraft } from './planTypes';
import { readPlan } from './readPlan';
import { kabutoGuidedPlanJson, labelledKabutoPlanJson } from './fixtures/planFixtures';
import i18n from '../../i18n';

const t = i18n.t.bind(i18n);

const BUILD = { planVersion: 1, toolVersion: '0.14.0', engineVersion: 10, moveSearch: true };
const VALLEY = writeFoldOp(valleyAt(0.5)) as FoldDraft['steps'][number]['op'];

function labelledMove() {
  const json = labelledKabutoPlanJson();
  const move = json.steps.find(
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    (s: Record<string, any>) => s.kind === 'move' && s.locating?.by === 'construction'
  );
  move.locating.how = { kind: 'by_eye' };
  move.label = 'By eye';
  return { json, moveIndex: json.steps.indexOf(move) as number };
}

/** With no creasing plan, no step made a crease a sentence could name by its step. */
function unnameCreases(value: unknown): void {
  if (Array.isArray(value)) return value.forEach(unnameCreases);
  if (value === null || typeof value !== 'object') return;
  const part = value as Record<string, unknown>;
  if (part.kind === 'crease' && 'made_by' in part) part.made_by = null;
  Object.values(part).forEach(unnameCreases);
}

function recordWith(creasing = true): { record: InstructionsRecord; moveIndex: number } {
  const { json, moveIndex } = labelledMove();
  if (!creasing) {
    json.creasing = null;
    unnameCreases(json.steps);
  }
  const plan = readPlan(json);
  const draft: FoldDraft = {
    paper: { shape: { kind: 'square' }, startSide: 'front' },
    steps: plan.steps.map((_, planStep) => ({ planStep, op: VALLEY })),
  };
  return { record: recordOf({ plan, foldDraft: draft }, 'rev', BUILD), moveIndex };
}

function fakeDeps(log: string[] = []) {
  let owned: string[] = [];
  const captured: { requests: number[]; sides: string[]; sequenceId: string }[] = [];
  const pulledEntries: SentDiagramEntry[][] = [];
  const pulledCards: number[] = [];
  const cardSentences: string[] = [];
  let shown: string | null = null;
  const deps: OutputDeps = {
    t,
    diagramStepCount: () => 0,
    foldTitle: 'Instructions',
    now: () => 7,
    appendFoldSequence: (held) => {
      log.push('append');
      shown = held.document.id;
      owned = held.document.steps.map((step) => step.id);
      return held.document.id;
    },
    shownFoldSequenceId: () => shown,
    foldStepIds: () => owned,
    pullCards: async (cards) => {
      log.push('cards');
      pulledCards.push(cards.length);
      cardSentences.push(...cards.map((card) => card.sentence));
      return 'pulled';
    },
    captureFoldSteps: async (sequenceId, requests) => {
      log.push('capture');
      captured.push({
        sequenceId,
        requests: requests.map((r) => r.planStep),
        sides: requests.map((r) => `${r.moment}:${r.side}`),
      });
      return requests.map((r): CapturedFoldStep => ({
        planStep: r.planStep,
        entry: { text: `Fold words ${r.planStep}` } as unknown as SentDiagramEntry,
      }));
    },
    pullFoldEntries: async (entries) => {
      log.push('fold');
      pulledEntries.push([...entries]);
      return 'pulled';
    },
  };
  return {
    deps,
    captured,
    pulledEntries,
    pulledCards,
    cardSentences,
    setShown: (id: string | null) => (shown = id),
  };
}

describe('buildCards', () => {
  it('pulls the creasing plan’s cards and records that it did', async () => {
    const { record } = recordWith();
    const { deps, pulledCards } = fakeDeps();
    const result = await buildCards(record, deps);
    expect(result).toEqual({ status: 'built', outputs: [{ kind: 'cards', at: 7 }] });
    expect(pulledCards).toEqual([record.plan.creasing!.steps.length]);
  });

  it('refuses a plan with no precreases to show', async () => {
    const { record } = recordWith(false);
    const { deps } = fakeDeps();
    await expect(buildCards(record, deps)).resolves.toEqual({
      status: 'refused',
      reason: 'no-cards',
    });
  });

  it('builds nothing from a failed plan', async () => {
    const { record } = recordWith();
    const failed = { ...record, plan: { ...record.plan, status: 'failed' as const } };
    const { deps, pulledCards } = fakeDeps();
    await expect(buildCards(failed, deps)).resolves.toEqual({
      status: 'refused',
      reason: 'no-plan',
    });
    expect(pulledCards).toEqual([]);
  });
});

describe('buildFoldSequence', () => {
  it('adds the draft as a new sequence and says which', () => {
    const { record } = recordWith();
    const { deps } = fakeDeps();
    const result = buildFoldSequence(record, deps);
    expect(result).toMatchObject({
      status: 'built',
      outputs: [{ kind: 'fold-sequence', at: 7 }],
    });
    if (result.status !== 'built') return;
    expect(result.outputs[0]!.sequenceId).toMatch(/^fold-/);
  });

  it('adds nothing when the draft was refused, and names the step as the dialog numbers it', () => {
    const { record } = recordWith();
    // Plan step 5 is the last pinch of the kabuto's third crease.
    const refused = {
      ...record,
      foldDraft: { refused: { step: 5, reason: 'the fold landed differently' } },
    };
    const log: string[] = [];
    const { deps } = fakeDeps(log);
    expect(buildFoldSequence(refused, deps)).toEqual({
      status: 'refused',
      reason: 'fold-draft-refused',
      step: 3,
    });
    expect(log).toEqual([]);
  });

  it('adds nothing when the sequence could not be added', () => {
    const { record } = recordWith();
    const { deps } = fakeDeps();
    expect(buildFoldSequence(record, { ...deps, appendFoldSequence: () => null })).toEqual({
      status: 'refused',
      reason: 'fold-sequence-not-added',
    });
  });
});

describe('buildDiagram', () => {
  it('pulls the cards first, then the Fold steps, in plan order', async () => {
    const { record } = recordWith();
    const log: string[] = [];
    const { deps, captured } = fakeDeps(log);
    const result = await buildDiagram(record, deps);
    expect(log).toEqual(['append', 'cards', 'capture', 'fold']);
    expect(result).toMatchObject({ status: 'built' });
    const planSteps = captured[0]!.requests;
    expect(planSteps).toEqual([...planSteps].sort((a, b) => a - b));
  });

  it('leaves the precreases to the cards, which already show them', async () => {
    const { record } = recordWith();
    const { deps, captured } = fakeDeps();
    await buildDiagram(record, deps);
    const kinds = captured[0]!.requests.map((i) => record.plan.steps[i]!.kind.kind);
    expect(kinds).not.toContain('precrease');
    expect(kinds).toContain('turn_over');
  });

  it('takes the precreases from Fold when there are no cards', async () => {
    const { record } = recordWith(false);
    const log: string[] = [];
    const { deps, captured } = fakeDeps(log);
    await buildDiagram(record, deps);
    expect(log).toEqual(['append', 'capture', 'fold']);
    const last = record.plan.steps.length - 1;
    expect(captured[0]!.requests).toEqual([...record.plan.steps.map((_, i) => i), last, last]);
  });

  it('writes each Fold step’s text through draftText, keeping the plan’s label', async () => {
    const { record, moveIndex } = recordWith();
    const { deps, pulledEntries } = fakeDeps();
    await buildDiagram(record, deps);
    const texts = pulledEntries[0]!.map((entry) => ('kind' in entry ? null : entry.text));
    expect(texts).toContain(`Fold words ${moveIndex} (By eye)`);
    expect(texts.at(-2)).toBe('The finished model.');
    expect(texts.at(-1)).toBe('The finished model, seen from the back.');
    const plain = texts.slice(0, -2).filter((text) => text !== null && !text.includes('By eye'));
    expect(plain.length).toBe(texts.length - 3);
    for (const text of plain) expect(text).toMatch(/^Fold words \d+$/);
  });

  it('keeps every label on the cards too', async () => {
    const { record } = recordWith();
    const seen: string[] = [];
    const { deps } = fakeDeps();
    await buildDiagram(record, {
      ...deps,
      pullCards: async (cards) => {
        seen.push(...cards.map((card) => card.sentence));
        return 'pulled';
      },
    });
    expect(seen.filter((text) => text.includes('By eye'))).toHaveLength(1);
    expect(seen.filter((text) => text.includes('Approximate'))).toHaveLength(1);
  });

  it('says it made the Fold sequence when it had to install it', async () => {
    const { record } = recordWith();
    const { deps } = fakeDeps();
    const result = await buildDiagram(record, deps);
    if (result.status !== 'built') throw new Error('expected a diagram');
    expect(result.outputs.map((o) => o.kind)).toEqual(['fold-sequence', 'diagram']);
  });

  it('reuses the Fold sequence it made when that is still the one shown', async () => {
    const { record } = recordWith();
    const log: string[] = [];
    const { deps, setShown } = fakeDeps(log);
    const first = await buildFoldSequence(record, deps);
    if (first.status !== 'built') throw new Error('expected a sequence');
    const again = { ...record, built: first.outputs };
    setShown(first.outputs[0]!.sequenceId!);
    log.length = 0;
    const result = await buildDiagram(again, deps);
    expect(log).not.toContain('append');
    expect(result).toMatchObject({ status: 'built', outputs: [{ kind: 'diagram' }] });
  });

  it('adds nothing when the draft was refused', async () => {
    const { record } = recordWith();
    const refused = { ...record, foldDraft: { refused: { step: 2, reason: 'no' } } };
    const log: string[] = [];
    const { deps } = fakeDeps(log);
    await expect(buildDiagram(refused, deps)).resolves.toEqual({
      status: 'refused',
      reason: 'fold-draft-refused',
      step: 3,
    });
    expect(log).toEqual([]);
  });

  it('says so when the Fold capture fails, and adds no Fold steps', async () => {
    const { record } = recordWith();
    const log: string[] = [];
    const { deps } = fakeDeps(log);
    const result = await buildDiagram(record, { ...deps, captureFoldSteps: async () => null });
    expect(result).toEqual({ status: 'refused', reason: 'capture-failed' });
    expect(log).not.toContain('fold');
  });
});

describe('buildDiagram of a guided collapse', () => {
  function guidedRecord(): InstructionsRecord {
    const plan = readPlan(kabutoGuidedPlanJson());
    const draft: FoldDraft = {
      paper: { shape: { kind: 'square' }, startSide: 'front' },
      steps: plan.steps.map((_, planStep) => ({ planStep, op: VALLEY })),
    };
    return recordOf({ plan, foldDraft: draft }, 'rev', BUILD);
  }

  it('follows the collapse with the card that numbers its areas, then the finished model front and back', async () => {
    const record = guidedRecord();
    const collapse = record.plan.steps.length - 1;
    const log: string[] = [];
    const { deps, captured, pulledEntries, cardSentences } = fakeDeps(log);
    const result = await buildDiagram(record, deps);
    expect(result).toMatchObject({ status: 'built' });
    expect(log).toEqual(['append', 'cards', 'capture', 'fold', 'cards', 'fold']);
    expect(captured[0]!.requests).toEqual([collapse, collapse, collapse]);
    expect(captured[0]!.sides).toEqual(['before:front', 'after:front', 'after:back']);
    const texts = pulledEntries.map((run) => run.map((e) => ('kind' in e ? null : e.text)));
    expect(texts[0]).toHaveLength(1);
    expect(texts[0]![0]).toMatch(/^Fold words \d+ Before collapsing, sharpen every crease/);
    expect(texts[1]).toEqual(['The finished model.', 'The finished model, seen from the back.']);
    const order = cardSentences.at(-1)!;
    expect(order).toMatch(
      /^Suggested order\. The areas fold together, so expect to move between them\./
    );
    expect(order).toContain('Start with area 1');
    expect(order).toContain('Areas 2 and 3 are mirror images');
  });

  it('says nothing of an order a plan from an older build does not have', async () => {
    const json = kabutoGuidedPlanJson();
    delete json.steps.find((s: Record<string, unknown>) => s.kind === 'guided_collapse').order;
    const plan = readPlan(json);
    const draft: FoldDraft = {
      paper: { shape: { kind: 'square' }, startSide: 'front' },
      steps: plan.steps.map((_, planStep) => ({ planStep, op: VALLEY })),
    };
    const log: string[] = [];
    const { deps } = fakeDeps(log);
    await buildDiagram(recordOf({ plan, foldDraft: draft }, 'rev', BUILD), deps);
    expect(log).toEqual(['append', 'cards', 'capture', 'fold']);
  });

  it('adds nothing more when the order card is refused', async () => {
    const log: string[] = [];
    const { deps } = fakeDeps(log);
    let pulls = 0;
    const result = await buildDiagram(guidedRecord(), {
      ...deps,
      pullCards: async () => (++pulls === 1 ? 'pulled' : 'refused'),
    });
    expect(result).toEqual({ status: 'refused', reason: 'cards-refused' });
    expect(log).toEqual(['append', 'capture', 'fold']);
  });
});
