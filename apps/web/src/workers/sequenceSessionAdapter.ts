/**
 * The one place the sequence worker meets the Rust half's wasm glue
 * (`crates/oristudio-fold-wasm/src/sequence/session.rs`). Everything else in the
 * web half is written against the port in
 * `cp-workspace/instructions/instructionsPort.ts`, and the shapes the two
 * halves disagree on are reconciled here and nowhere else:
 *
 * - `InstructionsSession.open` throws a refusal envelope; the port answers one.
 * - `layerOpening`, `pickFromDialog` and `pickListed` mark an answer that is not
 *   a refusal with `status: 'ok'`; the port's answers carry no status.
 *
 * Every other answer crosses as the session gives it: `forms().listed` is a
 * count, a Fold draft's `planStep` and a refused draft's `step` are indices into
 * `plan.steps`, the draft carries its `paper` and each compound step its
 * `choices`, and `complete()` counts a search still running as stopped.
 *
 * The session lives until the worker that holds it is terminated, which frees
 * the module's memory with it.
 */
import init, {
  InstructionsSession,
  sequenceCapabilities,
} from '../generated/oristudio-fold-wasm/oristudio_fold_wasm';
import {
  isRefused,
  type CompleteAnswer,
  type InstructionLimits,
  type InstructionsForms,
  type InstructionsOpenInput,
  type InstructionsSessionPort,
  type LayerOpening,
  type Refused,
  type SearchProgress,
  type SequenceCapabilities,
} from '../cp-workspace/instructions/instructionsPort';

type Ok<T> = T & { readonly status: 'ok' };

/** `InstructionsSession` as the Rust half answers (`lib.rs`'s TypeScript sketch). */
interface WasmSession {
  forms(): InstructionsForms;
  formPictures(listed: number): { front: string; back: string };
  layerOpening(): Ok<LayerOpening> | Refused;
  pickFromDialog(digest: string, relations: Uint32Array): Ok<{ choice: number[] }> | Refused;
  pickListed(listed: number): Ok<{ choice: number[] }> | Refused;
  search(budgetMs: number): SearchProgress;
  stop(): void;
  complete(): CompleteAnswer;
}

let ready: Promise<void> | null = null;

/** The module, loaded once; a load that failed is forgotten so the next call tries again. */
function ensureReady(): Promise<void> {
  if (ready) return ready;
  const starting = init().then(() => undefined);
  ready = starting;
  starting.catch(() => {
    if (ready === starting) ready = null;
  });
  return starting;
}

function withoutOk<T extends object>(answer: Ok<T> | Refused): T | Refused {
  if (isRefused(answer)) return answer;
  const { status: _ok, ...rest } = answer;
  return rest as unknown as T;
}

function portOver(session: WasmSession): InstructionsSessionPort {
  return {
    forms: async () => session.forms(),
    formPictures: async (listed) => session.formPictures(listed),
    layerOpening: async () => withoutOk(session.layerOpening()),
    pickFromDialog: async (digest, relations) =>
      withoutOk(session.pickFromDialog(digest, relations)),
    pickListed: async (listed) => withoutOk(session.pickListed(listed)),
    search: async (budgetMs) => session.search(budgetMs),
    stop: async () => session.stop(),
    complete: async () => session.complete(),
  };
}

export async function readSequenceCapabilities(): Promise<SequenceCapabilities> {
  await ensureReady();
  return sequenceCapabilities() as SequenceCapabilities;
}

export async function openSequenceSession(
  input: InstructionsOpenInput,
  limits: InstructionLimits
): Promise<InstructionsSessionPort | Refused> {
  await ensureReady();
  let session: WasmSession;
  try {
    session = InstructionsSession.open(input.foldText, input.cpJson, limits) as WasmSession;
  } catch (thrown) {
    if (isRefused(thrown)) return thrown;
    throw thrown;
  }
  return portOver(session);
}
