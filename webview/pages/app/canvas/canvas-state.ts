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
