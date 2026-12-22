/**
 * One Make instructions run, in a worker that lives for that run and is then
 * terminated (`store/workspaceStore/sequenceRuntime.ts`).
 *
 * The search runs in slices, so a Stop message is read between them; Cancel
 * terminates the worker, which needs no cooperation. The worker holds the
 * session the adapter opened and answers the port's calls one for one. It does
 * not interpret a plan: the answers cross as the Rust half wrote them and are
 * read once, on the main thread, by `readPlan`.
 *
 * A thrown error crosses comlink as a bare message, so each call turns what it
 * catches into `{ code, message }`, which the run driver reads.
 */
import { expose } from 'comlink';
import type {
  CompleteAnswer,
  InstructionLimits,
  InstructionsForms,
  InstructionsOpenInput,
  InstructionsSessionPort,
  LayerOpening,
  Refused,
  SearchProgress,
  SequenceCapabilities,
} from '../cp-workspace/instructions/instructionsPort';
import { isSequenceUnavailableError } from '../cp-workspace/instructions/instructionsPort';
import { openSequenceSession, readSequenceCapabilities } from './sequenceSessionAdapter';

let session: InstructionsSessionPort | null = null;

function normalizeError(error: unknown): { code: string; message: string } {
  if (isSequenceUnavailableError(error)) return { code: error.code, message: error.message };
  if (error && typeof error === 'object' && 'code' in error && 'message' in error) {
    const { code, message } = error as { code: unknown; message: unknown };
    if (typeof code === 'string' && typeof message === 'string') return { code, message };
  }
  return {
    code: 'sequence_failed',
    message: error instanceof Error ? error.message : String(error),
  };
}

async function call<T>(run: (open: InstructionsSessionPort) => Promise<T>): Promise<T> {
  if (!session) throw { code: 'sequence_not_open', message: 'The session was not opened.' };
  try {
    return await run(session);
  } catch (error) {
    throw normalizeError(error);
  }
}

const api = {
  async capabilities(): Promise<SequenceCapabilities> {
    try {
      return await readSequenceCapabilities();
    } catch (error) {
      throw normalizeError(error);
    }
  },
  /** Open the session on a pattern. A build with no session answers a refusal, not a crash. */
  async open(
    input: InstructionsOpenInput,
    limits: InstructionLimits
  ): Promise<{ status: 'opened' } | Refused> {
    try {
      const opened = await openSequenceSession(input, limits);
      if ('status' in opened && opened.status === 'refused') return opened;
      session = opened as InstructionsSessionPort;
      return { status: 'opened' };
    } catch (error) {
      const { code, message } = normalizeError(error);
      return { status: 'refused', refusal: { code, message } };
    }
  },
  forms: (): Promise<InstructionsForms | Refused> => call((s) => s.forms()),
  formPictures: (listed: number): Promise<{ front: string; back: string } | Refused> =>
    call((s) => s.formPictures(listed)),
  layerOpening: (): Promise<LayerOpening | Refused> => call((s) => s.layerOpening()),
  pickFromDialog: (digest: string, relations: Uint32Array) =>
    call((s) => s.pickFromDialog(digest, relations)),
  pickListed: (listed: number) => call((s) => s.pickListed(listed)),
  search: (budgetMs: number): Promise<SearchProgress> => call((s) => s.search(budgetMs)),
  stop: (): Promise<void> => call((s) => s.stop()),
  complete: (): Promise<CompleteAnswer> => call((s) => s.complete()),
};

export type SequenceWorkerApi = typeof api;

expose(api);
