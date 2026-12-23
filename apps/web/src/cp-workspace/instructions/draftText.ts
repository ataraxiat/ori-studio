/**
 * The only place step text that carries an accuracy label is written.
 *
 * Every output that shows a plan step as words (a References card, a Diagram
 * step, the dialog's row) takes its text from here, so a step labelled
 * "Approximate" or "By eye" cannot reach a page without the label. The PDF
 * paints step text, so the label reaches the PDF with no change to the file
 * format. A boundary test holds every labelled step of a labelled plan to it.
 */
import type { CreasingPlan, CreasingStep, Step } from './planTypes';
import {
  creasingInstruction,
  descriptionSentence,
  howLabel,
  stepSentences,
  type CreaseNumbering,
} from './stepWording';

/** What a fold by eye says on a card, whose picture shows the line to fold. */
export const BY_EYE_PICTURE_SENTENCE = 'Fold by eye along the line the picture shows.';

export interface DraftTextInput {
  /** The instruction; null when the step has none to say (a fold by eye). */
  readonly sentence: string | null;
  /** What the step's locating earns; null for an exact step. */
  readonly label: string | null;
}

export function draftText({ sentence, label }: DraftTextInput): string {
  const body = sentence?.trim() ?? '';
  if (!label) return body;
  return body ? `${body} (${label})` : label;
}

/**
 * A plan step's text. `said` replaces the plan's own sentences with other
 * words for the same step, as the Fold workspace's replay words a fold; the
 * label stays the plan's.
 */
export function planStepText(
  step: Pick<Step, 'locating' | 'references' | 'label'>,
  numberOf: CreaseNumbering,
  said?: string
): string {
  return draftText({
    sentence: said ?? stepSentences(step, numberOf).join(' '),
    label: step.label,
  });
}

/**
 * A creasing step's words without its label: its instruction (the
 * construction, how much to crease, the points it names) and what it meets.
 * Null for a fold by eye, which has no construction to say.
 */
export function creasingSentence(
  creasing: CreasingPlan,
  step: CreasingStep,
  numberOf: CreaseNumbering
): string | null {
  const instruction = creasingInstruction(creasing, step, numberOf);
  if (instruction === null) return null;
  const description = step.description ? descriptionSentence(step.description, numberOf) : null;
  return description ? `${instruction} ${description}` : instruction;
}

/** A creasing step's card text: its words, or the picture for a fold by eye, and its label. */
export function creasingStepText(
  creasing: CreasingPlan,
  step: CreasingStep,
  numberOf: CreaseNumbering
): string {
  return draftText({
    sentence: creasingSentence(creasing, step, numberOf) ?? BY_EYE_PICTURE_SENTENCE,
    label: howLabel(step.how),
  });
}
