import { describe, expect, it } from 'vitest';
import i18n from '../../i18n';
import { instructionsRows, moveTitle } from './instructionsRows';
import type { MoveFamily } from './planTypes';
import { readPlan } from './readPlan';
import { cranePlanJson, kabutoPlanJson, labelledKabutoPlanJson } from './fixtures/planFixtures';

const t = i18n.t.bind(i18n);

describe('instructionsRows', () => {
  it('makes one row per step, numbered from 1, with its label', () => {
    const plan = readPlan(labelledKabutoPlanJson());
    const rows = instructionsRows(t, plan);
    expect(rows).toHaveLength(plan.steps.length);
    expect(rows.map((r) => r.number)).toEqual(plan.steps.map((_, i) => i + 1));
    expect(rows.filter((r) => r.label !== null).map((r) => r.label)).toEqual([
      "Approximate: about 3.2% of the paper's side off",
      'By eye',
    ]);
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
