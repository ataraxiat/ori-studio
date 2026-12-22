import { wrap } from 'comlink';
import {
  isRefused,
  type InstructionLimits,
  type InstructionsOpenInput,
  type InstructionsSession,
  type InstructionsSessionPort,
  type Refused,
  type SequenceCapabilities,
} from '../../cp-workspace/instructions/instructionsPort';
import { attachWorkerDiagnostics, type WorkerFailure } from '../../lib/workerDiagnostics';
import type { SequenceWorkerApi } from '../../workers/sequenceWorker';

// Owns the Make instructions worker, after `precreaseRuntime.ts` and
// `engine/cpExactSolveSession.ts`: one worker per run, ended when the run ends.
//
// Not a singleton and not reference-counted. A run holds the Fold engine's
// session and a search in progress, which are expensive to keep and cheap to
// rebuild, and Cancel has to end them at once. The worker is therefore spawned
// by `openSequenceSession` for one run and terminated by `terminate`, which a
// run's registry entry calls on Cancel, on its own end and on a crash.
//
// `terminate()` does not reject comlink's outstanding promises (see
// `whilePrecreaseClientAlive`), so every call is raced against the session's
// end: `end` rejects everything waiting first, and only then ends the worker.

type SessionFailure = { code: string; message: string };

/** What a port call answers; comlink types a call with several answers as a union of promises. */
type Answer<K extends keyof InstructionsSessionPort> = Awaited<
  ReturnType<InstructionsSessionPort[K]>
>;

function workerLost(failure: WorkerFailure): SessionFailure {
  return { code: 'worker_sequence', message: failure.message };
}

function released(): SessionFailure {
  return { code: 'sequence_released', message: 'The instructions run was ended.' };
}

/** A session on a new worker. Synchronous: comlink queues calls until the module has loaded. */
export function openSequenceSession(): InstructionsSession {
  const worker = new Worker(new URL('../../workers/sequenceWorker.ts', import.meta.url), {
    type: 'module',
  });
  const client = wrap<SequenceWorkerApi>(worker);

  let ended: SessionFailure | null = null;
  const waiting = new Set<(failure: SessionFailure) => void>();
  const detachDiagnostics = attachWorkerDiagnostics(worker, 'sequence', (failure) => {
    end(workerLost(failure));
    // The dialog tells the owner what stopped; the app's error toast would say it twice.
    return 'handled';
  });

  function end(failure: SessionFailure): void {
    if (ended) return;
    ended = failure;
    for (const waiter of [...waiting]) waiter(failure);
    waiting.clear();
    detachDiagnostics();
    worker.terminate();
  }

  function guarded<T>(pending: Promise<T>): Promise<T> {
    if (ended) return Promise.reject(ended);
    let release = () => {};
    const lost = new Promise<never>((_resolve, reject) => {
      const waiter = (failure: SessionFailure) => reject(failure);
      waiting.add(waiter);
      release = () => waiting.delete(waiter);
    });
    return Promise.race([pending, lost]).finally(release);
  }

  const port: InstructionsSessionPort = {
    forms: () => guarded<Answer<'forms'>>(client.forms()),
    formPictures: (listed) => guarded<Answer<'formPictures'>>(client.formPictures(listed)),
    layerOpening: () => guarded<Answer<'layerOpening'>>(client.layerOpening()),
    pickFromDialog: (digest, relations) =>
      guarded<Answer<'pickFromDialog'>>(client.pickFromDialog(digest, relations)),
    pickListed: (listed) => guarded<Answer<'pickListed'>>(client.pickListed(listed)),
    search: (budgetMs) => guarded(client.search(budgetMs)),
    stop: () => guarded(client.stop()),
    complete: () => guarded<Answer<'complete'>>(client.complete()),
  };

  return {
    async open(
      input: InstructionsOpenInput,
      limits: InstructionLimits
    ): Promise<InstructionsSessionPort | Refused> {
      const opened = await guarded<Refused | { status: 'opened' }>(client.open(input, limits));
      return isRefused(opened) ? opened : port;
    },
    terminate: () => end(released()),
  };
}

let capabilities: Promise<SequenceCapabilities> | null = null;

/**
 * What this build's sequencer is, read once through a worker of its own that is
 * ended straight after. Needed to say whether a saved plan is out of date, and
 * whether this build names moves, without starting a run.
 */
export function loadSequenceCapabilities(): Promise<SequenceCapabilities> {
  capabilities ??= readCapabilities().catch((error: unknown) => {
    capabilities = null;
    throw error;
  });
  return capabilities;
}

async function readCapabilities(): Promise<SequenceCapabilities> {
  const worker = new Worker(new URL('../../workers/sequenceWorker.ts', import.meta.url), {
    type: 'module',
  });
  const client = wrap<SequenceWorkerApi>(worker);
  let detach = () => {};
  const lost = new Promise<never>((_resolve, reject) => {
    detach = attachWorkerDiagnostics(worker, 'sequence', (failure) => {
      reject(workerLost(failure));
      return 'handled';
    });
  });
  try {
    return await Promise.race([client.capabilities(), lost]);
  } finally {
    detach();
    worker.terminate();
  }
}

export function resetSequenceCapabilitiesForTests(): void {
  capabilities = null;
}
