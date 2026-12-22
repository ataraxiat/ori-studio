/**
 * The one place the sequence worker meets the Rust half's wasm glue.
 *
 * **The coordinator fills this in when the Rust half lands.** Everything else
 * in the web half (the worker, the runtime, the run driver, the dialog) is
 * written against the port in `cp-workspace/instructions/instructionsPort.ts`
 * and never imports the generated glue. Until then each function throws
 * `SequenceUnavailableError`, which the worker turns into a refusal the dialog
 * shows as "not available in this build".
 *
 * What goes here:
 *
 * ```ts
 * import init, { InstructionsSession, sequenceCapabilities } from
 *   '../generated/oristudio-fold-wasm/oristudio_fold_wasm';
 *
 * let ready: Promise<void> | null = null;
 * const ensureReady = () => (ready ??= init().then(() => undefined));
 *
 * export async function readSequenceCapabilities() {
 *   await ensureReady();
 *   return sequenceCapabilities() as SequenceCapabilities;
 * }
 *
 * export async function openSequenceSession(input, limits) {
 *   await ensureReady();
 *   const session = InstructionsSession.open(input.foldText, input.cpJson, limits);
 *   return portOver(session); // each method awaits nothing: the calls are synchronous wasm
 * }
 * ```
 *
 * `portOver` maps the session's methods one for one onto
 * `InstructionsSessionPort` (the shapes are the Rust half's, camelCase), and
 * frees the session when the worker ends.
 */
import {
  SequenceUnavailableError,
  type InstructionLimits,
  type InstructionsOpenInput,
  type InstructionsSessionPort,
  type Refused,
  type SequenceCapabilities,
} from '../cp-workspace/instructions/instructionsPort';

export async function readSequenceCapabilities(): Promise<SequenceCapabilities> {
  throw new SequenceUnavailableError();
}

export async function openSequenceSession(
  _input: InstructionsOpenInput,
  _limits: InstructionLimits
): Promise<InstructionsSessionPort | Refused> {
  throw new SequenceUnavailableError();
}
