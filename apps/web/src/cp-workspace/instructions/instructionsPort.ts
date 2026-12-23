/**
 * The contract between the web half of Make instructions and the sequence
 * session the Rust half builds in `oristudio-fold-wasm`
 * (`crates/oristudio-fold-wasm/src/sequence/`). The run driver, the worker and
 * the tests are all written against {@link InstructionsSessionPort}; only the
 * adapter in `workers/sequenceSessionAdapter.ts` knows the generated glue.
 *
 * Envelopes use camelCase keys. A `plan` inside one is the sequencer's own
 * serde JSON, unread until `readPlan` has been through it.
 */
import type { FoldImportLayerOpening } from '../../fold/engine/foldEngineIoWire';
import type { StopReason } from './planTypes';

export interface SequenceCapabilities {
  readonly planVersion: number;
  readonly toolVersion: string;
  readonly engineVersion: number;
  /** False in a build that finds no named moves: a plan there is a known base or a guided collapse. */
  readonly moveSearch: boolean;
}

export interface InstructionsForms {
  readonly count: { readonly orders: number; readonly exact: boolean };
  /** How many of the orders can be picked from a list. */
  readonly listed: number;
  /** More orders exist than are listed. */
  readonly more: boolean;
}

/** An engine refusal, as the session returns it. */
export interface Refused {
  readonly status: 'refused';
  readonly refusal: { readonly code: string; readonly message: string };
}

export function isRefused(value: unknown): value is Refused {
  return (
    typeof value === 'object' &&
    value !== null &&
    (value as { status?: unknown }).status === 'refused' &&
    typeof (value as { refusal?: { code?: unknown } }).refusal?.code === 'string'
  );
}

/** The layer order opening the Fold import already gets from its bridge. */
export type LayerOpening = FoldImportLayerOpening;

/** Why a search ended; `null` while it can go on. */
export type StopReasonJson = StopReason;

/** `complete()`'s draft: `planStep` and a refusal's `step` are indices into `plan.steps`. */
export interface FoldDraftJson {
  readonly paper: { readonly shape: Record<string, unknown>; readonly startSide: string };
  readonly steps: readonly {
    readonly planStep: number;
    readonly op: Record<string, unknown>;
    readonly choices?: Record<string, unknown>;
  }[];
}

export type CompleteAnswer =
  | { readonly plan: unknown; readonly foldDraft: FoldDraftJson }
  | {
      readonly plan: unknown;
      readonly foldDraftRefused: { readonly step: number; readonly reason: string };
    };

export interface SearchProgress {
  readonly states: number;
  readonly elapsedMs: number;
  readonly done: StopReasonJson | null;
}

export interface InstructionsSessionPort {
  forms(): Promise<InstructionsForms | Refused>;
  /** The front and back pictures of listed order `listed`, as SVG text. */
  formPictures(listed: number): Promise<{ front: string; back: string } | Refused>;
  layerOpening(): Promise<LayerOpening | Refused>;
  pickFromDialog(digest: string, relations: Uint32Array): Promise<{ choice: number[] } | Refused>;
  pickListed(listed: number): Promise<{ choice: number[] } | Refused>;
  search(budgetMs: number): Promise<SearchProgress>;
  stop(): Promise<void>;
  complete(): Promise<CompleteAnswer>;
}

/** What the session is opened from: the pattern as FOLD text, and the kernel's CP JSON. */
export interface InstructionsOpenInput {
  readonly foldText: string;
  readonly cpJson: string;
}

export interface InstructionLimits {
  readonly maxStates: number;
  readonly timeBudgetMs: number;
}

/** The sequencer's own default per layer order (`Limits::default` in `sequencer.rs`). */
export const DEFAULT_INSTRUCTION_LIMITS: InstructionLimits = {
  maxStates: 20_000,
  timeBudgetMs: 60_000,
};

/**
 * A session's transport as the runtime hands it to a run: the port, plus how
 * it is opened and ended. The runtime is the only module that makes one.
 */
export interface InstructionsSession {
  /** Open the session on a pattern. Resolves to a refusal when the engine will not read it. */
  open(
    input: InstructionsOpenInput,
    limits: InstructionLimits
  ): Promise<InstructionsSessionPort | Refused>;
  /** End the run now: reject what is in flight, then end the worker. Idempotent. */
  terminate(): void;
}

/** A typed "this build has no sequence session", from the adapter the Rust half fills in. */
export class SequenceUnavailableError extends Error {
  readonly code = 'sequence_unavailable';

  constructor() {
    super('Make instructions is not available in this build.');
    this.name = 'SequenceUnavailableError';
  }
}

export function isSequenceUnavailableError(error: unknown): error is SequenceUnavailableError {
  return error instanceof SequenceUnavailableError;
}
