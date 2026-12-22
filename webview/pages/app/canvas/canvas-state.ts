import type { Part } from '../core/api';

/** A malformed tool call can put an entire document in its title. Never show it as a label. */
export function canvasTitle(value: unknown): string | null {
  if (typeof value !== 'string' || value.length > 240 || /[\r\n]|<(!doctype|html|script|body)\b/i.test(value)) return null;
  return value.trim() || null;
}

/** The requested id is not evidence that the operation was successful. Never show raw storage paths. */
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
  if (output?.startsWith('Canvas storage is locked.') || output?.includes('encrypted and locked')) return 'Unlock the system keychain and try again.';
  if (output?.startsWith('Missing canvas content.') || output === 'Give the canvas content.') return 'The model did not send the content in the right field.';
  return 'The save could not be confirmed. Check the Library before trying again.';
}
