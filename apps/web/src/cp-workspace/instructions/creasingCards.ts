/**
 * The plan's creasing plan as the cards the References pull takes.
 *
 * One card per creasing step, in plan order, each with a picture drawn from
 * the step's own geometry (the sheet, the creases made before it, the lines and
 * points its construction names, its own crease), and a turn-over card wherever
 * the side facing up changes. A card's text comes from `creasingStepText`, so
 * an "Approximate" or "By eye" step keeps its label on the card.
 *
 * No planner runs here: the cards and the dialog's rows read the same plan, so
 * they cannot disagree. Pure.
 */
import type { ReferencesDiagramCard } from '../references/referencesDiagramCards';
import type {
  StepDiagramModel,
  StepDiagramPrimitive,
} from '../../lib/stepDiagram/stepDiagramModel';
import { creasingStepText } from './draftText';
import type { CreasingPlan, CreasingStep, Part, Plan, Point, Segment } from './planTypes';
import { pointLetterName, type CreaseNumbering } from './stepWording';

export type CreasingCards =
  { readonly status: 'ok'; readonly cards: ReferencesDiagramCard[] } | { readonly status: 'none' };

function madeSegments(step: CreasingStep): readonly Segment[] {
  return step.made.kind === 'pinches' ? step.made.spans : [step.segment];
}

function line(segment: Segment, style: 'crease' | 'valley' | 'highlight' | 'pinch') {
  return { kind: 'line', from: segment[0], to: segment[1], style } satisfies StepDiagramPrimitive;
}

function sheetModel(creasing: CreasingPlan, primitives: StepDiagramPrimitive[]): StepDiagramModel {
  const { width, height } = creasing.sheet;
  return {
    sheet: { width, height },
    primitives: [{ kind: 'sheet', width, height }, ...primitives],
  };
}

function earlier(creasing: CreasingPlan, before: number): StepDiagramPrimitive[] {
  return creasing.steps
    .slice(0, before)
    .flatMap((step) => madeSegments(step).map((segment) => line(segment, 'crease')));
}

/** What the step's construction sights from: its lines, and its points with their letters. */
function references(step: CreasingStep): StepDiagramPrimitive[] {
  if (step.how.kind === 'by_eye') return [];
  const parts: readonly Part[] =
    step.how.kind === 'press' ? [step.how.along] : step.how.construction.inputs;
  return parts.flatMap((part): StepDiagramPrimitive[] => {
    switch (part.kind) {
      case 'edge':
      case 'crease':
        return [line(part.segment, 'highlight')];
      case 'corner':
        return [{ kind: 'point', at: part.at, style: 'highlight' }];
      case 'point':
        return [
          { kind: 'point', at: part.at, style: 'highlight' },
          {
            kind: 'label',
            at: part.at as Point,
            text: pointLetterName(part.letter),
            style: 'highlight',
          },
        ];
      case 'flap':
        return [];
    }
  });
}

function foldCard(
  creasing: CreasingPlan,
  index: number,
  number: number,
  numberOf: CreaseNumbering
): ReferencesDiagramCard {
  const step = creasing.steps[index]!;
  const own =
    step.made.kind === 'pinches'
      ? step.made.spans.map((span) => line(span, 'pinch'))
      : [line(step.segment, 'valley')];
  return {
    kind: 'fold',
    model: sheetModel(creasing, [...earlier(creasing, index), ...references(step), ...own]),
    mirrored: step.side === 'back',
    sentence: creasingStepText(creasing, step, numberOf),
    card: number,
    line: { n: [step.line.n[0], step.line.n[1]], d: step.line.d },
  };
}

function turnCard(
  creasing: CreasingPlan,
  before: number,
  facing: 'front' | 'back'
): ReferencesDiagramCard {
  const { width, height } = creasing.sheet;
  return {
    kind: 'turn-over',
    model: sheetModel(creasing, [
      ...earlier(creasing, before),
      { kind: 'turn-over', at: [width / 2, height / 2] },
    ]),
    mirrored: facing === 'back',
    sentence: '',
    card: null,
    line: null,
  };
}

/** `numberOf` is how the output the cards go into numbers the step that made a crease. */
export function creasingCards(
  plan: Pick<Plan, 'creasing' | 'start'>,
  numberOf: CreaseNumbering
): CreasingCards {
  const creasing = plan.creasing;
  if (!creasing || creasing.steps.length === 0) return { status: 'none' };
  const cards: ReferencesDiagramCard[] = [];
  let facing = plan.start;
  let number = 0;
  creasing.steps.forEach((step, index) => {
    if (step.side !== facing) {
      cards.push(turnCard(creasing, index, facing));
      facing = step.side;
    }
    number += 1;
    cards.push(foldCard(creasing, index, number, numberOf));
  });
  return { status: 'ok', cards };
}
