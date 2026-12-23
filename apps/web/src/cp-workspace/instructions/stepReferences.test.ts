/**
 * The words of every output never lie about a step: each "step N" in a
 * sentence names the step of that same output that made the crease the
 * sentence names, and every "Approximate" or "By eye" step keeps its label.
 *
 * The outputs are the dialog's rows and the Diagram (whose text the PDF
 * paints). The Fold sequence carries no plan sentence: its words are the
 * replay's own. The Diagram here already holds three of the owner's steps, so
 * its numbers start at 4.
 */
import { describe, expect, it } from 'vitest';
import type { SentDiagramEntry } from '../../diagram/document/diagramDocument';
import { valleyAt } from '../../fold/document/foldSequence.fixtures';
import { writeFoldOp } from '../../fold/document/foldSequenceFile';
import i18n from '../../i18n';
import type { ReferencesDiagramCard } from '../references/referencesDiagramCards';
import { buildDiagram, type CapturedFoldStep, type OutputDeps } from './buildInstructionsOutputs';
import { labelledKabutoPlanJson, planFixtures } from './fixtures/planFixtures';
import { recordOf } from './instructionsRecord';
import { instructionsRows } from './instructionsRows';
import { instructionSteps } from './instructionSteps';
import type { CreasingStep, FoldDraft, Part, Plan } from './planTypes';
import { readPlan } from './readPlan';
import { howLabel } from './stepWording';

const t = i18n.t.bind(i18n);
const BUILD = { planVersion: 1, toolVersion: '0.14.0', engineVersion: 10, moveSearch: false };
const VALLEY = writeFoldOp(valleyAt(0.5)) as FoldDraft['steps'][number]['op'];
const OWNER_STEPS = 3;

type Crease = Extract<Part, { kind: 'crease' }>;

/** Every crease a step's words can name by its step: in its construction, what it meets, and the marks it puts down. */
function namedCreases(plan: Plan, source: unknown, creasing: CreasingStep | null): Crease[] {
  const found: Crease[] = [];
  const visit = (value: unknown): void => {
    if (Array.isArray(value)) return value.forEach(visit);
    if (value === null || typeof value !== 'object') return;
    const part = value as Part;
    if (part.kind === 'crease' && part.made_by !== null) found.push(part);
    Object.values(value).forEach(visit);
  };
  visit(source);
  if (creasing) visit(plan.creasing!.marks.map((mark) => mark.through));
  return found;
}

/** Whether `crease` lies on the line creasing step `maker` made. */
function madeBy(maker: CreasingStep, crease: Crease): boolean {
  const { n, d } = maker.line;
  return crease.segment.every(([x, y]) => Math.abs(n[0] * x + n[1] * y - d) <= 1e-6);
}

function stepNumbersIn(text: string): number[] {
  return [...text.matchAll(/\bstep (\d+)\b/g)].map((m) => Number(m[1]));
}

/** One output entry: its number, its words, the creasing step that made it if it made a crease, and the creases its words can name. */
interface Entry {
  readonly number: number | null;
  readonly text: string;
  readonly maker: CreasingStep | null;
  readonly names: readonly Crease[];
}

/** Every "step N" in an entry names an entry numbered N that made a crease the words can name. */
function referencesHold(entries: readonly Entry[]): number {
  let checked = 0;
  for (const entry of entries) {
    for (const n of stepNumbersIn(entry.text)) {
      const target = entries.find((e) => e.number === n);
      expect(target?.maker, `"${entry.text}" names step ${n}, which made no crease`).toBeTruthy();
      const named = entry.names.filter((crease) => madeBy(target!.maker!, crease));
      expect(named.length, `"${entry.text}": step ${n} made none of its creases`).toBeGreaterThan(
        0
      );
      expect(named.some((crease) => crease.made_by === target!.maker!.id)).toBe(true);
      checked += 1;
    }
  }
  return checked;
}

function dialogEntries(plan: Plan): Entry[] {
  const rows = instructionsRows(t, plan);
  return instructionSteps(plan).map((step, i) => {
    const row = rows[i]!;
    const text = [row.sentence, row.label ?? ''].join(' ');
    if (step.kind === 'crease') {
      return {
        number: row.number,
        text,
        maker: step.creasing,
        names: namedCreases(plan, [step.creasing.how, step.creasing.description], step.creasing),
      };
    }
    const planStep = plan.steps[step.planStep]!;
    return {
      number: row.number,
      text,
      maker: null,
      names: namedCreases(plan, planStep.locating, null),
    };
  });
}

async function diagramEntries(plan: Plan): Promise<Entry[]> {
  const foldDraft: FoldDraft = {
    paper: { shape: { kind: 'square' }, startSide: 'front' },
    steps: plan.steps.map((_, planStep) => ({ planStep, op: VALLEY })),
  };
  const record = recordOf({ plan, foldDraft }, 'rev', BUILD);
  type Pulled =
    | { readonly kind: 'card'; readonly card: ReferencesDiagramCard }
    | { readonly kind: 'entry'; readonly entry: SentDiagramEntry };
  const pulled: Pulled[] = [];
  let shown: string | null = null;
  let owned: string[] = [];
  const deps: OutputDeps = {
    t,
    diagramStepCount: () => OWNER_STEPS,
    foldTitle: 'Instructions',
    now: () => 1,
    appendFoldSequence: (held) => {
      shown = held.document.id;
      owned = held.document.steps.map((step) => step.id);
      return shown;
    },
    shownFoldSequenceId: () => shown,
    foldStepIds: () => owned,
    pullCards: async (more) => {
      pulled.push(...more.map((card): Pulled => ({ kind: 'card', card })));
      return 'pulled';
    },
    captureFoldSteps: async (_sequence, requests) =>
      requests.map((r): CapturedFoldStep => ({
        planStep: r.planStep,
        entry: { text: 'Fold words.' } as unknown as SentDiagramEntry,
      })),
    pullFoldEntries: async (entries) => {
      pulled.push(...entries.map((entry): Pulled => ({ kind: 'entry', entry })));
      return 'pulled';
    },
  };
  const built = await buildDiagram(record, deps);
  expect(built.status).toBe('built');
  let number = OWNER_STEPS;
  const creasing = plan.creasing?.steps ?? [];
  let fold = 0;
  let entry = 0;
  const requests = instructionSteps(plan).filter((s) => s.kind === 'plan');
  const entries = pulled.map((item): Entry => {
    if (item.kind === 'card') {
      if (item.card.kind === 'turn-over') return { number: null, text: '', maker: null, names: [] };
      if (item.card.card === null) {
        return { number: ++number, text: item.card.sentence, maker: null, names: [] };
      }
      const maker = creasing[fold++]!;
      return {
        number: ++number,
        text: item.card.sentence,
        maker,
        names: namedCreases(plan, [maker.how, maker.description], maker),
      };
    }
    if ('kind' in item.entry) return { number: null, text: '', maker: null, names: [] };
    const step = requests[entry++];
    const names =
      step?.kind === 'plan' ? namedCreases(plan, plan.steps[step.planStep]!.locating, null) : [];
    return { number: ++number, text: item.entry.text, maker: null, names };
  });
  return entries;
}

const fixtures = { ...planFixtures(), 'kabuto-labelled': labelledKabutoPlanJson() };

describe('every "step N" names the step of its own output that made the crease', () => {
  it.each(Object.entries(fixtures))('in the dialog: %s', (_name, json) => {
    const plan = readPlan(json);
    const checked = referencesHold(dialogEntries(plan));
    if (plan.creasing?.steps.some((s) => s.how.kind !== 'by_eye'))
      expect(checked).toBeGreaterThan(0);
  });

  it.each(Object.entries(fixtures))('in the Diagram and so the PDF: %s', async (_name, json) => {
    const plan = readPlan(json);
    const entries = await diagramEntries(plan);
    const checked = referencesHold(entries);
    if (plan.creasing?.steps.some((s) => s.how.kind !== 'by_eye'))
      expect(checked).toBeGreaterThan(0);
    expect(Math.min(...entries.flatMap((e) => (e.number === null ? [] : [e.number])))).toBe(
      OWNER_STEPS + 1
    );
  });
});

describe('the dialog and the Diagram number their steps alike', () => {
  it.each(Object.entries(fixtures))('%s', async (_name, json) => {
    const plan = readPlan(json);
    const dialog = dialogEntries(plan).flatMap((e) => (e.number === null ? [] : [e.number]));
    const diagram = (await diagramEntries(plan)).flatMap((e) =>
      e.number === null ? [] : [e.number - OWNER_STEPS]
    );
    expect(diagram.slice(0, dialog.length)).toEqual(dialog);
  });
});

describe('every labelled step keeps its label in every output', () => {
  it.each(Object.entries(fixtures))('%s', async (_name, json) => {
    const plan = readPlan(json);
    const labels = (plan.creasing?.steps ?? []).flatMap((s) => howLabel(s.how) ?? []);
    const later = plan.steps
      .filter((s) => s.kind.kind !== 'precrease')
      .flatMap((s) => s.label ?? []);
    const count = (texts: string[], label: string) => texts.filter((x) => x.includes(label)).length;
    const dialog = dialogEntries(plan).map((e) => e.text);
    const diagram = (await diagramEntries(plan)).map((e) => e.text);
    for (const label of new Set([...labels, ...later])) {
      const wanted = [...labels, ...later].filter((l) => l === label).length;
      expect(count(dialog, label), label).toBe(wanted);
      expect(count(diagram, label), label).toBe(wanted);
    }
  });
});

describe('every pinch says it is a pinch and where', () => {
  it.each(Object.entries(fixtures))('%s', (_name, json) => {
    const plan = readPlan(json);
    const pinched = instructionSteps(plan).filter(
      (s) =>
        s.kind === 'crease' &&
        s.creasing.made.kind === 'pinches' &&
        s.creasing.how.kind !== 'by_eye'
    );
    const rows = dialogEntries(plan);
    for (const step of pinched) {
      expect(rows[step.number! - 1]!.text).toMatch(
        /creasing only a short pinch( where it meets [^.]+)?\./
      );
    }
  });
});
