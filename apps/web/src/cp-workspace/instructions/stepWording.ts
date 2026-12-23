/**
 * The sequencer's step words, in TypeScript: the sentence a construction makes,
 * the instruction a creasing step shows, and the label a locating earns. Ports
 * `Part::name`, `Construction::sentence`, `How::sentence`,
 * `CreasingPlan::instruction`, `Description::sentence` and `Accuracy::label`
 * from `crates/oristudio-sequence/src/creasing/model.rs`, because the plan JSON
 * carries the facts and not the sentences. `stepWording.parity.test.ts` holds
 * the port to the words the crate writes for the plan fixtures
 * (`fixtures/sentences.json`).
 *
 * A crease is named by the step that made it, and each output numbers its
 * steps its own way, so every sentence takes the output's
 * {@link CreaseNumbering}.
 *
 * `readPlan` uses {@link howLabel} to check the label a step arrives with,
 * as `StepWire::try_from` does, so a step cannot claim more than its locating
 * earns. Pure.
 */
import type {
  Construction,
  CornerName,
  CreasingPlan,
  CreasingStep,
  Description,
  EdgeSide,
  How,
  Locating,
  Mark,
  Part,
  Point,
  Step,
} from './planTypes';

/**
 * The number an output gives the step of the creasing plan that made a
 * crease. The plan's own numbering is the creasing step's id.
 */
export type CreaseNumbering = (madeBy: number) => number;

export const planNumbering: CreaseNumbering = (madeBy) => madeBy;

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

export function partName(part: Part, numberOf: CreaseNumbering): string {
  switch (part.kind) {
    case 'edge':
      return part.side ? `the ${SIDE_WORD[part.side]} edge` : 'the edge';
    case 'corner':
      return part.corner ? `the ${CORNER_WORDS[part.corner]} corner` : 'the corner';
    case 'crease':
      return part.made_by !== null
        ? `the crease from step ${numberOf(part.made_by)}`
        : 'the crease';
    case 'point':
      return `point ${pointLetterName(part.letter)}`;
    case 'flap':
      return 'the visible flap';
  }
}

export function constructionSentence(
  construction: Construction,
  numberOf: CreaseNumbering
): string {
  const n = (i: number) => partName(construction.inputs[i]!, numberOf);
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
export function howSentence(how: How, numberOf: CreaseNumbering): string | null {
  switch (how.kind) {
    case 'exact':
    case 'approximate':
      return constructionSentence(how.construction, numberOf);
    case 'press':
      return `Press ${partName(how.along, numberOf)} a little further, where the next fold meets it.`;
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

export function descriptionSentence(description: Description, numberOf: CreaseNumbering): string {
  return `It meets ${partName(description.edge, numberOf)}, ${fractionWords(
    description.numerator,
    description.denominator
  )} of the way along it from ${partName(description.from, numberOf)}.`;
}

/** The sequencer's tolerance (`oristudio_geometry::TOL`). */
const TOL = 1e-6;

/** Whether the construction can make more than one crease (axioms 3, 5 and 6), as `has_mirror_roots`. */
function hasMirrorRoots(how: How): boolean {
  return (
    (how.kind === 'exact' || how.kind === 'approximate') &&
    [3, 5, 6].includes(how.construction.axiom)
  );
}

/** Where a crease reaches the edge of the paper, as `end_name`: a corner, an edge, or null. */
function endName(sheet: CreasingPlan['sheet'], at: Point): string | null {
  const near = (a: number, b: number) => Math.abs(a - b) <= TOL;
  const corner = (
    [
      ['sw', 0, 0],
      ['se', sheet.width, 0],
      ['nw', 0, sheet.height],
      ['ne', sheet.width, sheet.height],
    ] as const
  ).find(([, x, y]) => near(at[0], x) && near(at[1], y));
  if (corner) return `the ${CORNER_WORDS[corner[0]]} corner`;
  const side: EdgeSide | null = near(at[0], 0)
    ? 'left'
    : near(at[0], sheet.width)
      ? 'right'
      : near(at[1], 0)
        ? 'bottom'
        : near(at[1], sheet.height)
          ? 'top'
          : null;
  return side ? `the ${SIDE_WORD[side]} edge` : null;
}

/** The marks a step puts on the paper that a later step uses, as `CreasingPlan::introduced`. */
function introduced(creasing: CreasingPlan, step: CreasingStep): Mark[] {
  const later = creasing.steps.slice(step.id);
  const used = (letter: number) =>
    later.some(
      (s) =>
        (s.how.kind === 'exact' || s.how.kind === 'approximate') &&
        s.how.construction.inputs.some((part) => part.kind === 'point' && part.letter === letter)
    );
  return creasing.marks.filter((mark) => {
    const makers = mark.through.flatMap((part) =>
      part.kind === 'crease' && part.made_by !== null ? [part.made_by] : []
    );
    return makers.length > 0 && Math.max(...makers) === step.id && used(mark.letter);
  });
}

/**
 * A creasing step as the instructions word it, as `CreasingPlan::instruction`:
 * the construction, how much of the crease to make, and the points it puts on
 * the paper that later steps use. Null for a fold by eye, which shows its
 * target instead.
 */
export function creasingInstruction(
  creasing: CreasingPlan,
  step: CreasingStep,
  numberOf: CreaseNumbering
): string | null {
  const said = howSentence(step.how, numberOf);
  if (said === null) return null;
  const base = said.replace(/\.+$/, '');
  const marks = introduced(creasing, step);
  const meets = (mark: Mark) => {
    const other = mark.through.find(
      (part) => !(part.kind === 'crease' && part.made_by === step.id)
    );
    return other ? partName(other, numberOf) : 'another crease';
  };
  let text: string;
  if (step.made.kind === 'whole') {
    const from = endName(creasing.sheet, step.segment[0]);
    const to = endName(creasing.sheet, step.segment[1]);
    text =
      hasMirrorRoots(step.how) && from && to
        ? `${base}, so the crease runs from ${from} to ${to}.`
        : `${base}.`;
  } else {
    text =
      marks.length === 0
        ? `${base}, creasing only a short pinch.`
        : `${base}, creasing only a short pinch where it meets ${meets(marks[0]!)}.`;
  }
  marks.forEach((mark, index) => {
    const place =
      step.made.kind === 'pinches' && index === 0
        ? 'Call that point'
        : `Call the point where it meets ${meets(mark)} point`;
    text += ` ${place} ${pointLetterName(mark.letter)}.`;
  });
  return text;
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
export function locatingSentences(locating: Locating, numberOf: CreaseNumbering): string[] {
  if (locating.by === 'existing') return [partName(locating.part, numberOf)];
  const sentence = howSentence(locating.how, numberOf);
  return sentence === null ? [] : [sentence];
}

/** The instruction text a step shows besides its label, as `Step::sentences`. */
export function stepSentences(
  step: Pick<Step, 'locating' | 'references'>,
  numberOf: CreaseNumbering
): string[] {
  return [
    ...(step.locating ? locatingSentences(step.locating, numberOf) : []),
    ...step.references.map((reference) => reference.name),
  ];
}
