import type { ChatEvent } from '../core/api';

export function popOptimistic(turns: { index: number; role: string }[] | undefined): boolean {
  if (!turns) return false;
  const last = turns[turns.length - 1];
  if (last?.index !== -1 || last.role !== 'user') return false;
  turns.pop();
  return true;
}

/** Correlate only the first turn started after our send. A stale error before
 * Started belongs to an earlier turn. Queued tasks may be cancelled before starting. */
export class Submissions {
  private pending = new Map<string, { started: boolean; finish: (saved: boolean) => void }>();

  has(id: string) {
    return this.pending.has(id);
  }

  begin(id: string) {
    return new Promise<boolean>((finish) => this.pending.set(id, { started: false, finish }));
  }

  reject(id: string) {
    this.pending.get(id)?.finish(false);
    this.pending.delete(id);
  }

  /** True when a terminal event belongs to a message that was never stored. */
  receive(event: ChatEvent) {
    const id = event.conversationId;
    const entry = this.pending.get(id);
    if (!entry) return false;
    if (event.type === 'started') entry.started = true;
    if (entry.started && (event.type === 'submitted' || (event.type === 'done' && !event.cancelled))) {
      entry.finish(true);
      this.pending.delete(id);
    }
    if ((event.type === 'error' && entry.started) || (event.type === 'done' && event.cancelled)) {
      this.reject(id);
      return true;
    }
    return false;
  }
}

export const submissions = new Submissions();
