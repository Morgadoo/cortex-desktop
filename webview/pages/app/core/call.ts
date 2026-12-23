/**
 * Backend calls with one way of reporting failure. `call` shows the error as a toast and then
 * rejects, so the caller stops where it would have; `callQuiet` is for the calls whose failure
 * is deliberately not shown (a signal, a best-effort refresh), so that silence is a visible choice.
 */
import { tauriInvoke } from '../../../shared/tauri';
import { OTHER_FAILURE, readFailure, showFailure, type Failure } from '../ui/failure';
import { toast } from '../ui/overlay';
import { blockedSentence, showBlocked } from './privado';
import type { Command as AppCommand } from './generated/commands';

/** A command the app registers, or one of a Tauri plugin's (`plugin:<name>|<command>`). */
export type Command = AppCommand | `plugin:${string}|${string}`;

/**
 * Invokes `command` and leaves failure to the caller, for code that reports it its own way. The
 * name is checked against the commands the app registers (`generated/commands.ts`).
 */
export function invoke<T = unknown>(command: Command, args?: TauriInvokeArgs): Promise<T> {
  return tauriInvoke<T>(command, args);
}

/** Invokes `command`; on failure shows the error and rejects with it. */
export async function call<T = unknown>(command: Command, args?: TauriInvokeArgs): Promise<T> {
  try {
    return await tauriInvoke<T>(command, args);
  } catch (e) {
    throw showError(e);
  }
}

/** Waits for an action; on failure says what did not happen, with the program's words under Details, and rejects. */
export async function attempted<T>(pending: Promise<T>, failure: Failure): Promise<T> {
  try {
    return await pending;
  } catch (e) {
    if (blockedSentence(e)) reportError(e);
    else showFailure(failure, e);
    throw e;
  }
}

/**
 * Waits for `pending`, work whose failure the user should see that is not a plain command (an
 * `api` wrapper, a refresh, reading a file); on failure shows the error as `call` does, or the
 * sentence `say` has for it, and rejects with it.
 */
export async function reported<T>(pending: T | Promise<T>, say?: (message: string) => string | null): Promise<T> {
  try {
    return await pending;
  } catch (e) {
    // `say` knows the failures that have a sentence of their own (a refusal the backend names by code).
    const known = say?.(String(e));
    if (!known) throw showError(e);
    reportError(known);
    throw e;
  }
}

function showError(e: unknown): unknown {
  reportError(e);
  return e;
}

/** Shows a failure caught outside `call` (a recording, a playback) the same way `call` does. */
export function reportError(e: unknown): void {
  // Privado's refusals say why in one sentence, with a link to the setting.
  const blocked = blockedSentence(e);
  if (blocked) {
    showBlocked(blocked);
    return;
  }
  // A program's own words are never a message that leaves by itself: they go under Details.
  if (readFailure(e).words) showFailure(OTHER_FAILURE, e);
  else toast(String(e).replace(/^Error:\s*/, ''), 'error');
}

/** Invokes `command`; a failure resolves to `undefined` and shows nothing. */
export function callQuiet<T = unknown>(command: Command, args?: TauriInvokeArgs): Promise<T | undefined> {
  return tauriInvoke<T>(command, args).catch(() => undefined);
}

/** Ends a chain after `call` (`.catch(shown)`): the failure is already on screen. */
export function shown(): undefined {
  return undefined;
}
