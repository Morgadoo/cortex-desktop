import type { Part } from '../core/api';
import { PROVIDER_SAVE_MESSAGE } from '../core/provider-save';

/** A malformed tool call can put an entire document in its title. Never show it as a label. */
export function canvasTitle(value: unknown): string | null {
  if (typeof value !== 'string' || value.length > 240 || /[\r\n]|<(!doctype|html|script|body)\b/i.test(value)) return null;
  return value.trim() || null;
}

/** Whether a call only read a part of an artifact, which leaves nothing new to open (`reading::asked`). */
export function readsCanvas(part: Part | undefined): boolean {
  if (part?.kind !== 'tool' || part.name !== 'canvas') return false;
  const { read, content, edits, files, page } = part.arguments;
  const changes = Boolean(content || page || [edits, files].some((list) => Array.isArray(list) && list.length));
  return !changes && typeof read === 'object' && read !== null && Object.keys(read).length > 0;
}

/**
 * What the canvas of a call is. The saved receipt says it: a rewrite is often sent as
 * `{id, content}` alone, so the call's own arguments only stand in until then. `kind` is null
 * while such a rewrite is still being saved.
 */
export function canvasSaved(part: Extract<Part, { kind: 'tool' }>): { kind: string | null; title: string | null; language: string } {
  let out: { kind?: unknown; title?: unknown; language?: unknown } = {};
  try {
    out = (part.output ? (JSON.parse(part.output) as typeof out | null) : null) ?? {};
  } catch {
    // An error's text, or an interrupted call's: the arguments are all there is.
  }
  const args = part.arguments;
  const text = (v: unknown) => (typeof v === 'string' && v ? v : null);
  // `files` and `page` only make apps; a new canvas with no kind is a document.
  const sent = text(args.kind) ?? (args.files || args.page ? 'app' : args.id ? null : 'document');
  return {
    kind: text(out.kind) ?? sent,
    title: canvasTitle(args.title) ?? canvasTitle(out.title),
    language: text(out.language) ?? text(args.language) ?? '',
  };
}

/**
 * Whether a canvas call has its own card. A failed one does only when the model did not try again
 * after it: the chat shows one error, and the earlier attempts stay in the activity list.
 */
export function canvasStandsAlone(parts: readonly Part[], index: number): boolean {
  const part = parts[index];
  if (part?.kind !== 'tool' || part.name !== 'canvas' || readsCanvas(part)) return false;
  return !part.isError || !parts.slice(index + 1).some((p) => p.kind === 'tool' && p.name === 'canvas');
}

/**
 * Why a canvas call has nothing to open; null when it was saved or is still being saved, and empty
 * when the reply says the reason itself. The requested id is not evidence that the operation was
 * successful. Never show raw storage paths.
 */
export function canvasIssue(part: Extract<Part, { kind: 'tool' }>, live: boolean): string | null {
  const output = part.output;
  if (!part.isError && output === null && live) return null;
  if (!part.isError && output) {
    try {
      const saved = JSON.parse(output) as { id?: unknown; version?: unknown };
      if (typeof saved.id === 'string' && saved.id && (!part.arguments.id || part.arguments.id === saved.id) && typeof saved.version === 'number' && Number.isSafeInteger(saved.version) && saved.version > 0) return null;
    } catch {
      // Older interrupted calls can lack a complete receipt.
    }
  }
  // The turn stops there and its last message gives the cause.
  if (output?.startsWith('Canvas storage is locked.')) return '';
  if (output?.includes('encrypted and locked')) return PROVIDER_SAVE_MESSAGE['keychain-unavailable'];
  if (output?.startsWith('Missing canvas content.') || output === 'Give the canvas content.') return 'The model did not send the content in the right field.';
  return 'The save could not be confirmed. Check the Library before trying again.';
}
