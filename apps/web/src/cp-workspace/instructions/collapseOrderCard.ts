/**
 * The picture that marks the areas of a guided collapse in the order to work
 * them (spec 6.4), as the References card the Diagram takes: the creased
 * sheet, and over it each area's point ringed and numbered from 1.
 *
 * The creases are drawn as the paper stands, in the card's own pen: the
 * collapse step before it already shows which are mountains and which are
 * valleys. No coordinate reaches the words, only the numbers on the picture.
 *
 * Pure: a plan's creasing sheet and its collapse's working order in, a card
 * out.
 */
import type { TFunction } from 'i18next';
import type { StepDiagramPrimitive } from '../../lib/stepDiagram/stepDiagramModel';
import type { ReferencesDiagramCard } from '../references/referencesDiagramCards';
import { draftText } from './draftText';
import { orderWords } from './instructionsWords';
import type { CreasingPlan, WorkingOrder } from './planTypes';

/**
 * The card for `order`, or null when the plan has no sheet to draw it on or
 * the order has no area.
 */
export function collapseOrderCard(
  t: TFunction,
  creasing: Pick<CreasingPlan, 'sheet'> | null,
  order: WorkingOrder
): ReferencesDiagramCard | null {
  if (!creasing || order.areas.length === 0) return null;
  const { width, height } = creasing.sheet;
  const creases = order.areas.flatMap((area) => area.creases);
  const marks = order.areas.flatMap((area, i): StepDiagramPrimitive[] => [
    { kind: 'point', at: area.vertex, style: 'highlight' },
    { kind: 'label', at: area.vertex, text: String(i + 1), style: 'highlight' },
  ]);
  return {
    kind: 'fold',
    model: {
      sheet: { width, height },
      primitives: [
        { kind: 'sheet', width, height },
        ...creases.map((crease): StepDiagramPrimitive => ({
          kind: 'line',
          from: crease.a,
          to: crease.b,
          style: 'crease',
        })),
        ...marks,
      ],
    },
    mirrored: false,
    sentence: draftText({ sentence: orderWords(t, order, creasing.sheet), label: null }),
    card: null,
    line: null,
  };
}
