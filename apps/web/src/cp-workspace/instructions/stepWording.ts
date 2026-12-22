/**
 * The sequencer's step words, in TypeScript: the sentence a construction makes
 * and the label a locating earns. Ports `Part::name`, `Construction::sentence`,
 * `How::sentence`, `Description::sentence` and `Accuracy::label` from
 * `crates/oristudio-sequence/src/creasing/model.rs`, because the plan JSON
 * carries the facts and not the sentences.
 *
 * `readPlan` uses {@link accuracyLabel} to check the label a step arrives with,
 * as `StepWire::try_from` does, so a step cannot claim more than its locating
 * earns. Pure.
 */
import type {
  Construction,
  CornerName,
  Description,
  EdgeSide,
  How,
  Locating,
  Part,
  Step,
} from './planTypes';

const SIDE_WORD: Record<EdgeSide, string> = {
  left: 'left',
  right: 'right',
  bottom: 'bottom',
  top: 'top',
};

const CORNER_WORDS: Record<CornerName, string> = {
  sw: 'bottom-left',
  se: 'bottom-right',
  nw: 'top-left',
  ne: 'top-right',
};

/** `A` to `Z`, then `A2`, `B2`, as `PointLetter::name`. */
export function pointLetterName(letter: number): string {
  const base = String.fromCharCode(65 + (letter % 26));
  const round = Math.floor(letter / 26);
  return round === 0 ? base : `${base}${round + 1}`;
}

export function partName(part: Part): string {
  switch (part.kind) {
    case 'edge':
      return part.side ? `the ${SIDE_WORD[part.side]} edge` : 'the edge';
    case 'corner':
      return part.corner ? `the ${CORNER_WORDS[part.corner]} corner` : 'the corner';
    case 'crease':
      return part.made_by !== null ? `the crease from step ${part.made_by}` : 'the crease';
    case 'point':
      return `point ${pointLetterName(part.letter)}`;
    case 'flap':
      return 'the visible flap';
  }
}

export function constructionSentence(construction: Construction): string {
  const n = (i: number) => partName(construction.inputs[i]!);
  const text = (() => {
    switch (construction.axiom) {
      case 1:
        return `Crease through ${n(0)} and ${n(1)}`;
      case 2:
      case 3:
        return `Fold ${n(0)} onto ${n(1)}`;
      case 4:
        return `Fold through ${n(0)}, with ${n(1)} folded onto itself`;
      case 5:
        return `Fold ${n(1)} onto ${n(2)}, with the crease passing through ${n(0)}`;
      case 6:
        return `Fold ${n(0)} onto ${n(1)} and ${n(2)} onto ${n(3)} together`;
      default:
        return `Fold ${n(0)} onto ${n(1)}, with ${n(2)} folded onto itself`;
    }
  })();
  return `${text}.`;
}

/** The instruction sentence; none for a fold by eye, whose card shows the target instead. */
export function howSentence(how: How): string | null {
  switch (how.kind) {
    case 'exact':
    case 'approximate':
      return constructionSentence(how.construction);
    case 'press':
      return `Press ${partName(how.along)} a little further, where the next fold meets it.`;
    case 'by_eye':
      return null;
  }
}

const NUMBERS = [
  'zero',
  'one',
  'two',
  'three',
  'four',
  'five',
  'six',
  'seven',
  'eight',
  'nine',
  'ten',
  'eleven',
  'twelve',
  'thirteen',
  'fourteen',
  'fifteen',
] as const;

const DENOMINATORS: Record<number, readonly [string, string]> = {
  2: ['half', 'halves'],
  3: ['third', 'thirds'],
  4: ['quarter', 'quarters'],
  5: ['fifth', 'fifths'],
  6: ['sixth', 'sixths'],
  7: ['seventh', 'sevenths'],
  8: ['eighth', 'eighths'],
  9: ['ninth', 'ninths'],
  10: ['tenth', 'tenths'],
  12: ['twelfth', 'twelfths'],
  16: ['sixteenth', 'sixteenths'],
};

function fractionWords(numerator: number, denominator: number): string {
  const number = NUMBERS[numerator] ?? 'many';
  const plural = numerator > 1;
  const word = DENOMINATORS[denominator] ?? ['sixteenth', 'sixteenths'];
  return `${number} ${plural ? word[1] : word[0]}`;
}

export function descriptionSentence(description: Description): string {
  return `It meets ${partName(description.edge)}, ${fractionWords(
    description.numerator,
    description.denominator
  )} of the way along it from ${partName(description.from)}.`;
}

/**
 * `value` to one decimal place as Rust's `{:.1}` writes it: a value that sits
 * exactly halfway rounds to the even digit, where `toFixed` rounds up. Only a
 * multiple of a quarter can sit exactly halfway at one decimal.
 */
export function oneDecimal(value: number): string {
  const tie = Number.isInteger(value * 4) && !Number.isInteger(value * 2);
  if (!tie) return value.toFixed(1);
  const tenths = value * 10;
  const down = Math.floor(tenths);
  const even = down % 2 === 0 ? down : down + 1;
  return (even / 10).toFixed(1);
}

export function approximateLabel(errorPercent: number): string {
  return `Approximate: about ${oneDecimal(errorPercent)}% of the paper's side off`;
}

export const BY_EYE_LABEL = 'By eye';

/** The words a locating earns: none when its line is found exactly. */
export function howLabel(how: How): string | null {
  switch (how.kind) {
    case 'exact':
    case 'press':
      return null;
    case 'approximate':
      return approximateLabel(how.error_percent);
    case 'by_eye':
      return BY_EYE_LABEL;
  }
}

export function howIsExact(how: How): boolean {
  return howLabel(how) === null;
}

export function locatingIsExact(locating: Locating): boolean {
  return locating.by === 'existing' ? true : howIsExact(locating.how);
}

export function locatingLabel(locating: Locating | null): string | null {
  return locating && locating.by === 'construction' ? howLabel(locating.how) : null;
}

/** The sentences a locating shows. */
export function locatingSentences(locating: Locating): string[] {
  if (locating.by === 'existing') return [partName(locating.part)];
  const sentence = howSentence(locating.how);
  return sentence === null ? [] : [sentence];
}

/** The instruction text a step shows besides its label, as `Step::sentences`. */
export function stepSentences(step: Pick<Step, 'locating' | 'references'>): string[] {
  return [
    ...(step.locating ? locatingSentences(step.locating) : []),
    ...step.references.map((reference) => reference.name),
  ];
}
