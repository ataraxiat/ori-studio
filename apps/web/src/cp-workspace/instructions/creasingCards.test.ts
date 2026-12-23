import { describe, expect, it } from 'vitest';
import { creasingCards } from './creasingCards';
import { readPlan } from './readPlan';
import { planNumbering } from './stepWording';
import { cranePlanJson, kabutoPlanJson, labelledKabutoPlanJson } from './fixtures/planFixtures';

describe('creasingCards', () => {
  it('makes one fold card per creasing step, numbered from 1', () => {
    const plan = readPlan(kabutoPlanJson());
    const cards = creasingCards(plan, planNumbering);
    expect(cards.status).toBe('ok');
    if (cards.status !== 'ok') return;
    const folds = cards.cards.filter((card) => card.kind === 'fold');
    expect(folds).toHaveLength(plan.creasing!.steps.length);
    expect(folds.map((card) => card.card)).toEqual(folds.map((_, i) => i + 1));
  });

  it('draws each card on the creasing plan sheet, with the creases made before it', () => {
    const plan = readPlan(kabutoPlanJson());
    const cards = creasingCards(plan, planNumbering);
    if (cards.status !== 'ok') throw new Error('expected cards');
    const third = cards.cards[2]!;
    expect(third.model.sheet).toMatchObject({ width: 1, height: 1 });
    const earlier = third.model.primitives.filter((p) => p.kind === 'line' && p.style === 'crease');
    expect(earlier).toHaveLength(2);
    expect(third.line).toEqual({
      n: plan.creasing!.steps[2]!.line.n,
      d: plan.creasing!.steps[2]!.line.d,
    });
  });

  it('keeps every label on the card that carries it', () => {
    const plan = readPlan(labelledKabutoPlanJson());
    const cards = creasingCards(plan, planNumbering);
    if (cards.status !== 'ok') throw new Error('expected cards');
    const sentences = cards.cards.map((card) => card.sentence);
    expect(sentences.filter((s) => s.includes('By eye'))).toHaveLength(1);
    expect(
      sentences.filter((s) => s.includes("Approximate: about 3.2% of the paper's side off"))
    ).toHaveLength(1);
    const byEye = cards.cards.find((card) => card.sentence.includes('By eye'))!;
    expect(byEye.card).toBe(2);
  });

  it('puts a turn-over where the side facing up changes', () => {
    const json = kabutoPlanJson();
    json.creasing.steps[3].side = 'back';
    json.creasing.steps[4].side = 'back';
    const cards = creasingCards(readPlan(json), planNumbering);
    if (cards.status !== 'ok') throw new Error('expected cards');
    const kinds = cards.cards.map((card) => card.kind);
    expect(kinds.filter((k) => k === 'turn-over')).toHaveLength(2);
    const firstTurn = kinds.indexOf('turn-over');
    expect(firstTurn).toBe(3);
    expect(cards.cards[firstTurn + 1]!.mirrored).toBe(true);
    expect(cards.cards[firstTurn]!.card).toBeNull();
    expect(cards.cards.filter((c) => c.kind === 'fold').map((c) => c.card)).toEqual(
      Array.from({ length: 10 }, (_, i) => i + 1)
    );
  });

  it('starts with a turn-over when the paper starts on the other side', () => {
    const json = kabutoPlanJson();
    json.start = 'back';
    const cards = creasingCards(readPlan(json), planNumbering);
    if (cards.status !== 'ok') throw new Error('expected cards');
    expect(cards.cards[0]!.kind).toBe('turn-over');
  });

  it('has no cards for a plan with no creasing plan', () => {
    const plan = readPlan(cranePlanJson());
    expect(creasingCards({ ...plan, creasing: null }, planNumbering)).toEqual({ status: 'none' });
  });
});
