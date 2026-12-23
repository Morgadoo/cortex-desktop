/** What the stand-in of `localStorage` sends from an app's frame, for both pages that host one. */

/** The message the stand-in sends (`chat/toolkit/canvas/storage.js`). */
export const STORAGE_METHOD = 'cortex/storage';

export interface Save {
  copy: string;
  revision: number;
  values: Record<string, string>;
}

/** `older`: an older version of the app tried to save, which it may not. */
export type Saved = { outcome: 'saved' | 'stale' | 'full' | 'older' };

/** Whether the message says that an older version tried to save. */
export const fromOlder = (params: unknown): boolean => (params as { older?: unknown } | null)?.older === true;

/** The save a message asks for; null when it is not one. */
export function saveOf(params: unknown): Save | null {
  const p = params as Partial<Save> | null;
  if (!p || typeof p.copy !== 'string' || !Number.isSafeInteger(p.revision) || p.revision! < 0) return null;
  const values = p.values as unknown;
  if (!values || typeof values !== 'object' || Array.isArray(values)) return null;
  if (Object.values(values).some((v) => typeof v !== 'string')) return null;
  return { copy: p.copy, revision: p.revision!, values: values as Record<string, string> };
}
