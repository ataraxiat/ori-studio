import { describe, expect, it } from 'vitest';
import i18n from '../../i18n';
import { collapseOrderCard } from './collapseOrderCard';
import { kabutoGuidedPlanJson, r069GuidedPlanJson } from './fixtures/planFixtures';
import { mirrorPairs, orderWords } from './instructionsWords';
import type { Plan, WorkingOrder } from './planTypes';
import { readPlan } from './readPlan';

const t = i18n.t.bind(i18n);

function orderOf(plan: Plan): WorkingOrder {
  const kind = plan.steps.find((s) => s.kind.kind === 'guided_collapse')!.kind;
  if (kind.kind !== 'guided_collapse' || kind.order === null) throw new Error('no working order');
  return kind.order;
}

const kabuto = readPlan(kabutoGuidedPlanJson());
const r069 = readPlan(r069GuidedPlanJson());

describe('orderWords', () => {
  it('says the order is a suggestion, which area is first and which areas are mirror images', () => {
    const words = orderWords(t, orderOf(kabuto), kabuto.creasing!.sheet);
    expect(
      words.startsWith('Suggested order. The areas fold together, so expect to move between them.')
    ).toBe(true);
    expect(words).toContain(
      'Start with area 1, the point inside the paper where the most creases meet.'
    );
    expect(words).toContain(
      'Areas 2 and 3 are mirror images of each other, so work them as a pair.'
    );
  });

  it('names no pair for a pattern with no mirror image', () => {
    const words = orderWords(t, orderOf(r069), r069.creasing!.sheet);
    expect(words).toContain('Suggested order.');
    expect(words).not.toMatch(/mirror/);
  });

  it('says only that area 1 is first when the order has one area', () => {
    const one: WorkingOrder = { ...orderOf(kabuto), areas: [orderOf(kabuto).areas[0]!] };
    const words = orderWords(t, one, null);
    expect(words).toContain('Start with area 1.');
    expect(words).not.toMatch(/numbers the areas|outwards/);
  });

  it('lists several pairs once each, in the order of the numbers', () => {
    const base = orderOf(kabuto).areas[0]!;
    const area = (mirror: number | null) => ({ ...base, mirror });
    const order: WorkingOrder = {
      ...orderOf(kabuto),
      areas: [area(null), area(2), area(1), area(4), area(3)],
    };
    expect(mirrorPairs(order)).toEqual([
      [2, 3],
      [4, 5],
    ]);
    expect(orderWords(t, order, null)).toContain(': 2 and 3, 4 and 5.');
  });

  it('uses no coordinate, degree or length', () => {
    for (const plan of [kabuto, r069]) {
      const words = orderWords(t, orderOf(plan), plan.creasing!.sheet);
      expect(words).not.toMatch(/\d+\.\d|°|\bcm\b|\bmm\b|degree/);
    }
  });
});

describe('collapseOrderCard', () => {
  it('numbers each area at its point over the creased sheet, and carries the words', () => {
    const order = orderOf(kabuto);
    const card = collapseOrderCard(t, kabuto.creasing, order)!;
    expect(card.mirrored).toBe(false);
    expect(card.model.sheet).toEqual({ width: 1, height: 1 });
    const labels = card.model.primitives.flatMap((p) => (p.kind === 'label' ? [p] : []));
    expect(labels.map((l) => l.text)).toEqual(order.areas.map((_, i) => String(i + 1)));
    expect(labels.map((l) => l.at)).toEqual(order.areas.map((a) => a.vertex));
    const lines = card.model.primitives.filter((p) => p.kind === 'line');
    expect(lines).toHaveLength(order.areas.reduce((n, a) => n + a.creases.length, 0));
    expect(card.sentence).toBe(orderWords(t, order, kabuto.creasing!.sheet));
  });

  it('is not made when the plan has no sheet to draw on', () => {
    expect(collapseOrderCard(t, null, orderOf(kabuto))).toBeNull();
    expect(collapseOrderCard(t, kabuto.creasing, { ...orderOf(kabuto), areas: [] })).toBeNull();
  });
});
