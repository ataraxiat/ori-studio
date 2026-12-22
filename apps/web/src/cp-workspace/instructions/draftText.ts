/**
 * The only place step text that carries an accuracy label is written.
 *
 * Every output that shows a plan step as words (a References card, a Diagram
 * step, the dialog's row) takes its text from here, so a step labelled
 * "Approximate" or "By eye" cannot reach a page without the label. The PDF
 * paints step text, so the label reaches the PDF with no change to the file
 * format. A boundary test holds every labelled step of a labelled plan to it.
 */
import type { CreasingStep, Step } from './planTypes';
import { descriptionSentence, howLabel, howSentence, stepSentences } from './stepWording';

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
  said?: string
): string {
  return draftText({
    sentence: said ?? stepSentences(step).join(' '),
    label: step.label,
  });
}

/** A creasing step's text: its construction sentence, what it meets, and its label. */
export function creasingStepText(step: Pick<CreasingStep, 'how' | 'description'>): string {
  const sentence = [
    howSentence(step.how),
    step.description ? descriptionSentence(step.description) : null,
  ]
    .filter((part): part is string => part !== null)
    .join(' ');
  return draftText({ sentence, label: howLabel(step.how) });
}
