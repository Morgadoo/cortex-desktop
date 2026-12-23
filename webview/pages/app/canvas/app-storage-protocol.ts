/** What the stand-in of `localStorage` sends from an app's frame, for both pages that host one. */

/** The message the stand-in sends (`chat/toolkit/canvas/storage.js`). */
export const STORAGE_METHOD = 'cortex/storage';

export interface Save {
  copy: string;
  revision: number;
  /** The copy's count of its saves. */
  sequence: number;
  values: Record<string, string>;
}

/** `older`: an older version of the app tried to save, which it may not. */
export type Saved = { outcome: 'saved' | 'stale' | 'full' | 'older' };

/** Whether the message says that an older version tried to save. */
export const fromOlder = (params: unknown): boolean => (params as { older?: unknown } | null)?.older === true;

/** The save a message asks for; null when it is not one. */
export function saveOf(params: unknown): Save | null {
  const p = params as Partial<Save> | null;
  const count = (n: unknown) => Number.isSafeInteger(n) && (n as number) >= 0;
  if (!p || typeof p.copy !== 'string' || !count(p.revision) || !count(p.sequence)) return null;
  const values = p.values as unknown;
  if (!values || typeof values !== 'object' || Array.isArray(values)) return null;
  if (Object.values(values).some((v) => typeof v !== 'string')) return null;
  return { copy: p.copy, revision: p.revision!, sequence: p.sequence!, values: values as Record<string, string> };
}

/** Asks the stand-in for what has not left it yet; its answer comes after that. */
export const FLUSH_METHOD = 'cortex/flush';
export const FLUSHED_METHOD = 'cortex/flushed';

/**
 * The saves on their way to the disk, by app. A copy loaded while one is still on its way would
 * start without it, so it waits for them first.
 */
export class Writes {
  private readonly pending = new Map<string, Set<Promise<unknown>>>();

  /** Counts `write` as on its way until it ends, and returns it. */
  add<T>(id: string, write: Promise<T>): Promise<T> {
    const mine = this.pending.get(id) ?? new Set();
    this.pending.set(id, mine.add(write));
    const done = () => {
      mine.delete(write);
      if (!mine.size) this.pending.delete(id);
    };
    void write.then(done, done);
    return write;
  }

  /** Runs `load` once the saves of app `id` on their way now have ended; at once when none is. */
  after(id: string, load: () => void) {
    const mine = this.pending.get(id);
    if (!mine) return load();
    void Promise.allSettled(mine).then(load);
  }
}
