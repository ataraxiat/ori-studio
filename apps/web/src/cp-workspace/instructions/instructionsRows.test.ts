import { describe, expect, it } from 'vitest';
import i18n from '../../i18n';
import { instructionsRows, moveTitle } from './instructionsRows';
import type { MoveFamily } from './planTypes';
import { readPlan } from './readPlan';
import {
  cranePlanJson,
  kabutoGuidedPlanJson,
  kabutoPlanJson,
  labelledKabutoPlanJson,
  r069GuidedPlanJson,
} from './fixtures/planFixtures';

const t = i18n.t.bind(i18n);

describe('instructionsRows', () => {
  it('makes one row per crease and per later step, numbered as the Diagram numbers them', () => {
    const plan = readPlan(labelledKabutoPlanJson());
    const rows = instructionsRows(t, plan);
    const creases = plan.creasing!.steps.length;
    const later = plan.steps.filter((s) => s.kind.kind !== 'precrease');
    expect(rows).toHaveLength(creases + later.length);
    let next = creases;
    expect(rows.map((r) => r.number)).toEqual([
      ...plan.creasing!.steps.map((_, i) => i + 1),
      ...later.map((s) => (s.kind.kind === 'turn_over' ? null : ++next)),
    ]);
    expect(rows.filter((r) => r.label !== null).map((r) => r.label)).toEqual([
      "Approximate: about 3.2% of the paper's side off",
      'By eye',
    ]);
  });

  it('shows a crease made in several pinches once, and says it is a pinch and where', () => {
    const plan = readPlan(kabutoPlanJson());
    expect(
      plan.steps.filter((s) => s.locating?.by === 'construction' && s.locating.step === 3)
    ).toHaveLength(4);
    const third = instructionsRows(t, plan)[2]!;
    expect(third.title).toBe('Make a pinch');
    expect(third.sentence).toMatch(
      /creasing only a short pinch where it meets .+\. Call that point [A-Z]\./
    );
  });

  it('points a fold by eye at its picture', () => {
    const rows = instructionsRows(t, readPlan(r069GuidedPlanJson()));
    const byEye = rows.filter((r) => r.label === 'By eye');
    expect(byEye).toHaveLength(5);
    for (const row of byEye) expect(row.sentence).toMatch(/^Fold by eye along the line .*picture/);
  });

  it('says which creases to sharpen before the guided collapse', () => {
    const rows = instructionsRows(t, readPlan(kabutoGuidedPlanJson()));
    expect(rows.at(-2)!.title).toBe('Collapse the creased paper');
    expect(rows.at(-2)!.sentence).toBe(
      'Before collapsing, sharpen every crease: first the 8 mountain folds, then the 9 valley folds. Then collapse the paper along them into the finished form.'
    );
  });

  it('gives the working order its own row after the collapse, numbered as the Diagram numbers it', () => {
    const plan = readPlan(kabutoGuidedPlanJson());
    const rows = instructionsRows(t, plan);
    const [collapse, order] = rows.slice(-2);
    expect(order!.number).toBe(collapse!.number! + 1);
    expect(order!.title).toBe('Work through the collapse in this order');
    expect(order!.sentence).toMatch(
      /^Suggested order\. The areas fold together, so expect to move between them\. /
    );
    expect(order!.sentence).toContain('Start with area 1');
    expect(order!.proofWords).toMatch(/^Guidance/);
    expect(order!.label).toBeNull();
  });

  it('gives a plan an older build wrote no row for an order it does not have', () => {
    const rows = instructionsRows(t, readPlan(cranePlanJson()));
    expect(rows.some((r) => r.title === 'Work through the collapse in this order')).toBe(false);
  });

  it('says how much of each step the engine proved', () => {
    const rows = instructionsRows(t, readPlan(labelledKabutoPlanJson()));
    expect(rows.find((r) => r.label === 'By eye')!.proofWords).toBe('Judged by eye, not proved');
    const exact = instructionsRows(t, readPlan(kabutoPlanJson()));
    expect(exact[0]!.proofWords).toBe('Proved by replay');
    const crane = instructionsRows(t, readPlan(cranePlanJson()));
    const collapse = crane.find((r) => r.proof === 'guidance')!;
    expect(collapse.title).toBe('Collapse the creased paper');
    expect(collapse.proofWords).toMatch(/^Guidance/);
  });

  it('says the construction of a precrease', () => {
    const rows = instructionsRows(t, readPlan(kabutoPlanJson()));
    expect(rows[0]!.title).toBe('Make a crease');
    expect(rows[0]!.sentence).toBe('Fold the bottom-left corner onto the bottom-right corner.');
  });

  it('says where a move works when its line is already on the paper', () => {
    const rows = instructionsRows(t, readPlan(kabutoPlanJson()));
    const move = rows.find((r) => r.title === 'Fold' && r.sentence.startsWith('Along'))!;
    expect(move.sentence).toMatch(/^Along the (crease( from step \d+)?|\w+ edge)\.$/);
  });
});

describe('move titles', () => {
  const families: MoveFamily[] = [
    'valley',
    'mountain',
    'inside_reverse',
    'outside_reverse',
    'petal',
    'squash',
    'rabbit_ear',
    'swivel',
    'crimp',
    'tuck',
    'open_sink',
    'closed_sink',
  ];

  it('never makes a fold-direction word from a plan', () => {
    for (const family of families) {
      expect(moveTitle(t, family)).not.toMatch(/valley|mountain/i);
    }
    const rows = [kabutoPlanJson(), cranePlanJson()].flatMap((json) =>
      instructionsRows(t, readPlan(json))
    );
    for (const row of rows)
      expect(`${row.title} ${row.proofWords}`).not.toMatch(/valley|mountain/i);
  });
});
