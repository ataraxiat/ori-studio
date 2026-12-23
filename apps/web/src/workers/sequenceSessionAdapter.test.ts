import { beforeEach, describe, expect, it, vi } from 'vitest';
import { isRefused } from '../cp-workspace/instructions/instructionsPort';
import { readFoldDraft, readPlan } from '../cp-workspace/instructions/readPlan';
import { kabutoPlanJson } from '../cp-workspace/instructions/fixtures/planFixtures';

const glue = vi.hoisted(() => ({
  init: vi.fn(async () => undefined),
  open: vi.fn(),
  capabilities: vi.fn(),
}));

vi.mock('../generated/oristudio-fold-wasm/oristudio_fold_wasm', () => ({
  default: glue.init,
  InstructionsSession: { open: glue.open },
  sequenceCapabilities: glue.capabilities,
}));

import { openSequenceSession, readSequenceCapabilities } from './sequenceSessionAdapter';

const INPUT = { foldText: '{"fold":1}', cpJson: '{"fold":1}' };
const LIMITS = { maxStates: 100, timeBudgetMs: 1_000 };
const refused = { status: 'refused', refusal: { code: 'import_layer_unavailable', message: 'no' } };

/** A session answering as `crates/oristudio-fold-wasm/src/sequence/session.rs` does. */
function rustSession(overrides: Record<string, unknown> = {}) {
  return {
    forms: () => ({ count: { orders: 9, exact: true }, listed: 9, more: false }),
    formPictures: () => ({ front: '<svg/>', back: '<svg/>' }),
    layerOpening: () => ({ status: 'ok', source: { digest: 'd' }, shown: {}, look: {} }),
    pickFromDialog: () => ({ status: 'ok', choice: [1, 0] }),
    pickListed: (listed: number) => ({ status: 'ok', choice: [listed] }),
    search: () => ({ states: 3, elapsedMs: 4, done: null }),
    stop: vi.fn(),
    complete: () => ({
      plan: kabutoPlanJson(),
      foldDraft: {
        paper: { shape: { kind: 'square' }, startSide: 'front' },
        steps: [
          { planStep: 0, op: { kind: 'precrease' } },
          { planStep: 2, op: { kind: 'squash' }, choices: { layers: [1] } },
        ],
      },
    }),
    ...overrides,
  };
}

async function opened(session = rustSession()) {
  glue.open.mockReturnValue(session);
  const port = await openSequenceSession(INPUT, LIMITS);
  if (isRefused(port)) throw new Error('expected a port');
  return port;
}

beforeEach(() => {
  glue.open.mockReset();
  glue.capabilities.mockReset();
});

describe('sequenceSessionAdapter', () => {
  it('opens the session on the export with the limits the run asked for', async () => {
    await opened();
    expect(glue.open).toHaveBeenCalledWith(INPUT.foldText, INPUT.cpJson, LIMITS);
  });

  it('answers the refusal open throws, and throws any other error', async () => {
    const refusal = { status: 'refused', refusal: { code: 'fold_unassigned', message: 'U' } };
    glue.open.mockImplementation(() => {
      throw refusal;
    });
    await expect(openSequenceSession(INPUT, LIMITS)).resolves.toEqual(refusal);
    const mistake = { code: 'invalid_input', message: 'limits' };
    glue.open.mockImplementation(() => {
      throw mistake;
    });
    await expect(openSequenceSession(INPUT, LIMITS)).rejects.toBe(mistake);
  });

  it('drops the ok status from an opening and from either pick', async () => {
    const port = await opened();
    await expect(port.layerOpening()).resolves.toEqual({
      source: { digest: 'd' },
      shown: {},
      look: {},
    });
    await expect(port.pickFromDialog('d', new Uint32Array([0, 1]))).resolves.toEqual({
      choice: [1, 0],
    });
    await expect(port.pickListed(4)).resolves.toEqual({ choice: [4] });
  });

  it('passes a refused opening or pick through as the port’s refusal', async () => {
    const port = await opened(
      rustSession({
        layerOpening: () => refused,
        pickFromDialog: () => refused,
        pickListed: () => refused,
      })
    );
    await expect(port.layerOpening()).resolves.toEqual(refused);
    await expect(port.pickFromDialog('d', new Uint32Array())).resolves.toEqual(refused);
    await expect(port.pickListed(0)).resolves.toEqual(refused);
  });

  it('reads forms().listed as a count', async () => {
    const port = await opened();
    await expect(port.forms()).resolves.toEqual({
      count: { orders: 9, exact: true },
      listed: 9,
      more: false,
    });
  });

  it('hands complete()’s draft over with its paper, its choices and plan-step indices', async () => {
    const port = await opened();
    const answer = await port.complete();
    if (!('foldDraft' in answer)) throw new Error('expected a draft');
    const plan = readPlan(answer.plan);
    const draft = readFoldDraft(answer.foldDraft, plan);
    expect(draft.paper).toEqual({ shape: { kind: 'square' }, startSide: 'front' });
    expect(draft.steps.map((s) => s.planStep)).toEqual([0, 2]);
    expect(draft.steps[1]!.choices).toEqual({ layers: [1] });
    expect(plan.steps[draft.steps[1]!.planStep]).toBe(plan.steps[2]);
  });

  it('stops the search and completes from what it found', async () => {
    const stop = vi.fn();
    const port = await opened(rustSession({ stop }));
    await port.stop();
    expect(stop).toHaveBeenCalledOnce();
    const answer = await port.complete();
    expect(readPlan(answer.plan).steps.length).toBeGreaterThan(0);
  });

  it('reads the build’s capabilities from the module', async () => {
    const capabilities = {
      planVersion: 1,
      toolVersion: '0.14.0',
      engineVersion: 10,
      moveSearch: true,
    };
    glue.capabilities.mockReturnValue(capabilities);
    await expect(readSequenceCapabilities()).resolves.toEqual(capabilities);
  });
});
