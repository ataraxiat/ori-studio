import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import '../../i18n';
import {
  closeInstructionsDialog,
  openInstructionsDialog,
  resetInstructionsDialogForTests,
  useInstructionsDialogStore,
  type RunRefusal,
} from '../../cp-workspace/instructions/instructionsDialogStore';
import type { InstructionsView } from '../../cp-workspace/instructions/useInstructionsView';
import { instructionSteps } from '../../cp-workspace/instructions/instructionSteps';
import type { FoldDraftOutcome } from '../../cp-workspace/instructions/runInstructions';
import {
  recordOf,
  type BuiltOutput,
  type InstructionsRecord,
} from '../../cp-workspace/instructions/instructionsRecord';
import type { InstructionsRun } from '../../cp-workspace/instructions/instructionsRuns';
import { readPlan } from '../../cp-workspace/instructions/readPlan';
import {
  cranePlanJson,
  kabutoPlanJson,
  labelledKabutoPlanJson,
} from '../../cp-workspace/instructions/fixtures/planFixtures';
import { InstructionsDialogMount } from './InstructionsDialogMount';

const mocks = vi.hoisted(() => ({
  view: null as unknown as InstructionsView,
  make: vi.fn(),
  stop: vi.fn(),
  cancel: vi.fn(),
  build: vi.fn(),
}));

vi.mock('../../cp-workspace/instructions/useInstructionsView', () => ({
  useInstructionsView: () => mocks.view,
}));
vi.mock('../../cp-workspace/instructions/useInstructionsRun', () => ({
  useInstructionsRun: () => ({
    make: mocks.make,
    stop: mocks.stop,
    cancel: mocks.cancel,
    build: mocks.build,
  }),
}));

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const CAPABILITIES = { planVersion: 1, toolVersion: '1.0', engineVersion: 3, moveSearch: true };
const DRAFT: FoldDraftOutcome = { steps: [] } as unknown as FoldDraftOutcome;

function recordFor(
  json: Record<string, unknown>,
  foldDraft: FoldDraftOutcome = DRAFT,
  built: BuiltOutput[] = []
): InstructionsRecord {
  return { ...recordOf({ plan: readPlan(json), foldDraft }, 'rev-1', CAPABILITIES), built };
}

function viewOf(overrides: Partial<InstructionsView> = {}): InstructionsView {
  return {
    run: null,
    record: null,
    capabilities: CAPABILITIES,
    freshness: null,
    refusal: null,
    listChoice: null,
    building: null,
    verbRefusal: null,
    ...overrides,
  };
}

const run = (overrides: Partial<InstructionsRun> = {}): InstructionsRun => ({
  runId: 1,
  startedAt: 0,
  stage: 'searching',
  states: 240,
  elapsedMs: 1500,
  stopping: false,
  ...overrides,
});

let root: Root;
let host: HTMLDivElement;

const text = () => document.body.textContent ?? '';
const button = (name: string | RegExp) =>
  [...document.querySelectorAll('button')].find((b) =>
    typeof name === 'string'
      ? (b.getAttribute('aria-label') ?? b.textContent) === name
      : name.test(b.getAttribute('aria-label') ?? b.textContent ?? '')
  ) as HTMLButtonElement | undefined;

async function show(view: InstructionsView) {
  mocks.view = view;
  await act(async () => {
    openInstructionsDialog();
    root.render(<InstructionsDialogMount />);
  });
}

async function press(name: string | RegExp) {
  const target = button(name);
  if (!target) throw new Error(`no button ${String(name)}`);
  await act(async () => target.click());
}

beforeEach(() => {
  vi.clearAllMocks();
  resetInstructionsDialogForTests();
  host = document.createElement('div');
  document.body.append(host);
  root = createRoot(host);
});

afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
});

describe('InstructionsDialog', () => {
  it('opens on Make instructions when nothing has been made', async () => {
    await show(viewOf());
    expect(document.querySelector('[role="dialog"]')).not.toBeNull();
    expect(button('Make instructions')).toBeDefined();
    expect(button('Stop')).toBeUndefined();
    expect(text()).not.toContain('Steps');
    await press('Make instructions');
    expect(mocks.make).toHaveBeenCalledTimes(1);
  });

  it('closes from its close button', async () => {
    await show(viewOf());
    await press(/^Close /);
    expect(document.querySelector('[role="dialog"]')).toBeNull();
  });

  it('shows the stage, the states and Stop and Cancel while it searches', async () => {
    await show(viewOf({ run: run() }));
    expect(text()).toContain('Searching for moves');
    expect(text()).toContain('240 states tried');
    expect(button('Make instructions')).toBeUndefined();
    await press('Stop');
    expect(mocks.stop).toHaveBeenCalledTimes(1);
    await press('Cancel');
    expect(mocks.cancel).toHaveBeenCalledTimes(1);
  });

  it('offers only Cancel before the search, and not Stop', async () => {
    await show(viewOf({ run: run({ stage: 'opening', states: 0, elapsedMs: 0 }) }));
    expect(text()).toContain('Reading the crease pattern');
    expect(button('Stop')).toBeUndefined();
    expect(button('Cancel')).toBeDefined();
  });

  it('says Stopping once Stop is pressed, and Stop cannot be pressed twice', async () => {
    await show(viewOf({ run: run({ stopping: true }) }));
    const stopping = button('Stopping…');
    expect(stopping).toBeDefined();
    expect(stopping!.disabled).toBe(true);
  });

  it('lists every step of the plan with how much of it was proved', async () => {
    const record = recordFor(labelledKabutoPlanJson());
    await show(viewOf({ record, freshness: 'fresh' }));
    expect(document.querySelectorAll('ol li[data-proof]')).toHaveLength(
      instructionSteps(record.plan).length
    );
    expect(text()).toContain('By eye');
    expect(text()).toContain('Judged by eye, not proved');
    expect(text()).toContain('Proved by replay');
    expect(text()).toContain("Approximate: about 3.2% of the paper's side off");
  });

  it('says the collapse of a plan is guidance and not proved', async () => {
    await show(viewOf({ record: recordFor(cranePlanJson()), freshness: 'fresh' }));
    expect(text()).toContain('Collapse the creased paper');
    expect(text()).toContain('Guidance: only the start and end are proved');
  });

  it('makes no fold-direction word from the plan', async () => {
    await show(viewOf({ record: recordFor(kabutoPlanJson()), freshness: 'fresh' }));
    const list = document.querySelector('ol')!.textContent ?? '';
    expect(list).not.toMatch(/valley|mountain/i);
  });

  it('builds each output from its own button', async () => {
    await show(viewOf({ record: recordFor(kabutoPlanJson()), freshness: 'fresh' }));
    await press('Precrease cards in the Diagram');
    await press('Fold sequence');
    await press('Diagram');
    expect(mocks.build.mock.calls.map(([kind]) => kind)).toEqual([
      'cards',
      'fold-sequence',
      'diagram',
    ]);
  });

  it('names an output that has been built', async () => {
    const built: BuiltOutput[] = [{ kind: 'cards', at: 1 }];
    await show(viewOf({ record: recordFor(kabutoPlanJson(), DRAFT, built), freshness: 'fresh' }));
    expect(text()).toContain('Precrease cards added');
  });

  it('disables the Fold sequence and the Diagram with the step and the reason when the draft was refused', async () => {
    const refused: FoldDraftOutcome = { refused: { step: 2, reason: 'a fold it cannot draw' } };
    await show(viewOf({ record: recordFor(kabutoPlanJson(), refused), freshness: 'fresh' }));
    const fold = button('Fold sequence')!;
    const diagram = button('Diagram')!;
    expect(fold.disabled).toBe(true);
    expect(diagram.disabled).toBe(true);
    expect(text()).toContain('Step 3: a fold it cannot draw');
    expect(button('Precrease cards in the Diagram')!.disabled).toBe(false);
  });

  it('offers no outputs for a plan that failed', async () => {
    const made = recordFor(kabutoPlanJson());
    const record: InstructionsRecord = {
      ...made,
      plan: { ...made.plan, status: 'failed', steps: [] },
    };
    await show(viewOf({ record, freshness: 'fresh' }));
    for (const name of ['Precrease cards in the Diagram', 'Fold sequence', 'Diagram']) {
      expect(button(name)!.disabled).toBe(true);
    }
    expect(text()).toContain('There is no plan to build this from');
  });

  it('warns when the crease pattern has changed since the plan was made', async () => {
    await show(viewOf({ record: recordFor(kabutoPlanJson()), freshness: 'pattern-changed' }));
    expect(text()).toContain('The crease pattern has changed since these instructions were made');
    expect(button('Make again')).toBeDefined();
  });

  it('warns when the plan was made with another version of the engine', async () => {
    await show(viewOf({ record: recordFor(kabutoPlanJson()), freshness: 'engine-changed' }));
    expect(text()).toContain('another version of the engine');
  });

  it('says what a run that ended without a plan was refused for', async () => {
    const refusal: RunRefusal = {
      stage: 'opening',
      code: 'no_finished_form',
      message: 'raw engine words',
    };
    await show(viewOf({ refusal }));
    expect(document.querySelector('[role="alert"]')?.textContent).toContain(
      'No finished form was found for this crease pattern.'
    );
  });

  it('gives the engine its own words for a refusal this app does not name', async () => {
    await show(
      viewOf({
        refusal: {
          stage: 'searching',
          code: 'something_else',
          message: 'The sheet is not square.',
        },
      })
    );
    expect(document.querySelector('[role="alert"]')?.textContent).toContain(
      'The sheet is not square.'
    );
  });

  it('names a refusal from an output verb', async () => {
    await show(
      viewOf({
        record: recordFor(kabutoPlanJson()),
        freshness: 'fresh',
        verbRefusal: { kind: 'diagram', reason: 'capture-failed' },
      })
    );
    expect(document.querySelector('[role="alert"]')?.textContent).toContain(
      'Fold could not draw the steps, so none were added.'
    );
  });

  it('shows the numbered list of forms and answers the one picked', async () => {
    const answer = vi.fn();
    const pictures = vi.fn(async () => ({
      front: '<svg xmlns="http://www.w3.org/2000/svg"/>',
      back: '<svg xmlns="http://www.w3.org/2000/svg"/>',
    }));
    await show(
      viewOf({
        run: run({ stage: 'choosing', states: 0, elapsedMs: 0 }),
        listChoice: {
          ask: { forms: { count: { orders: 3, exact: true }, listed: 2, more: false }, pictures },
          answer,
        },
      })
    );
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 0));
    });
    expect(document.querySelectorAll('[data-testid="instructions-form"]')).toHaveLength(2);
    expect(pictures).toHaveBeenCalledTimes(2);
    expect(document.querySelectorAll('img')).toHaveLength(4);
    await press('Use form 2');
    expect(answer).toHaveBeenCalledWith(1);
  });

  it('answers cancelled to a pending list when the dialog is closed', async () => {
    const answer = vi.fn();
    const pictures = vi.fn(async () => ({ front: '<svg/>', back: '<svg/>' }));
    await show(viewOf());
    await act(async () => {
      useInstructionsDialogStore.setState({
        listChoice: {
          ask: { forms: { count: { orders: 2, exact: true }, listed: 2, more: false }, pictures },
          answer,
        },
      });
      closeInstructionsDialog();
    });
    expect(answer).toHaveBeenCalledWith('cancelled');
  });
});
