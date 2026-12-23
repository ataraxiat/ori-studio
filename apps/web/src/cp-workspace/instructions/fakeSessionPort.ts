/**
 * A scripted session for the run driver's tests: the port the Rust half will
 * implement, answering from a list instead of from wasm.
 */
import type {
  CompleteAnswer,
  InstructionsForms,
  InstructionsSession,
  InstructionsSessionPort,
  Refused,
  SearchProgress,
} from './instructionsPort';
import { kabutoPlanJson } from './fixtures/planFixtures';

export const ONE_FORM: InstructionsForms = {
  count: { orders: 1, exact: true },
  listed: 1,
  more: false,
};
export const THREE_FORMS: InstructionsForms = {
  count: { orders: 3, exact: true },
  listed: 3,
  more: false,
};

export function refusal(code: string, message: string): Refused {
  return { status: 'refused', refusal: { code, message } };
}

export interface FakePort extends InstructionsSessionPort {
  /** Every call made, in order, by method name. */
  readonly calls: string[];
}

export interface FakeOptions {
  forms?: InstructionsForms | Refused;
  slices?: SearchProgress[];
  answer?: CompleteAnswer;
  /** Refuse the call to this method instead of answering it. */
  refuse?: Partial<Record<'layerOpening' | 'pickListed' | 'pickFromDialog' | 'forms', Refused>>;
  /** Never answer this method. */
  hang?: 'forms' | 'search' | 'complete';
  /** Called before each search slice answers, to let a test press Stop or Cancel midway. */
  onSearch?: (sliceIndex: number) => void;
}

export function keptPlanAnswer(): CompleteAnswer {
  return {
    plan: kabutoPlanJson(),
    foldDraft: { paper: { shape: { kind: 'square' }, startSide: 'front' }, steps: [] },
  };
}

export function fakePort(options: FakeOptions = {}): FakePort {
  const calls: string[] = [];
  const slices = options.slices ?? [
    { states: 4, elapsedMs: 100, done: null },
    { states: 9, elapsedMs: 200, done: null },
    { states: 10, elapsedMs: 250, done: 'complete' },
  ];
  let sliceIndex = 0;
  const never = <T>() => new Promise<T>(() => undefined);
  return {
    calls,
    async forms() {
      calls.push('forms');
      if (options.hang === 'forms') return never();
      return options.refuse?.forms ?? options.forms ?? ONE_FORM;
    },
    async formPictures(listed) {
      calls.push(`formPictures:${listed}`);
      return { front: '<svg/>', back: '<svg/>' };
    },
    async layerOpening() {
      calls.push('layerOpening');
      return options.refuse?.layerOpening ?? refusal('import_layer_unavailable', 'No opening.');
    },
    async pickFromDialog() {
      calls.push('pickFromDialog');
      return options.refuse?.pickFromDialog ?? { choice: [0, 0] };
    },
    async pickListed(listed) {
      calls.push(`pickListed:${listed}`);
      return options.refuse?.pickListed ?? { choice: [listed] };
    },
    async search() {
      calls.push('search');
      if (options.hang === 'search') return never();
      options.onSearch?.(sliceIndex);
      const slice = slices[Math.min(sliceIndex, slices.length - 1)]!;
      sliceIndex += 1;
      return slice;
    },
    async stop() {
      calls.push('stop');
    },
    async complete() {
      calls.push('complete');
      if (options.hang === 'complete') return never();
      return options.answer ?? keptPlanAnswer();
    },
  };
}

export function fakeSession(
  port: InstructionsSessionPort | Refused,
  hooks: { onTerminate?: () => void } = {}
): InstructionsSession {
  return {
    open: async () => port,
    terminate: () => hooks.onTerminate?.(),
  };
}
