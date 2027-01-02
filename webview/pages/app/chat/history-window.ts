import type { Conversation, Turn } from '../core/generated/ipc';

/** Load until a target is present, or until the whole conversation is available.
 * Never splice a different version into a transcript that's already on screen. */
export async function readBack(c: Conversation, read: (before: number) => Promise<Conversation>, reached: () => boolean) {
  while (c.older && !reached()) {
    const before = c.older;
    const page = await read(before);
    if (page.historyRevision !== c.historyRevision || before !== c.older || (page.older ?? 0) + page.turns.length !== before || !page.turns.length) return false;
    c.turns.unshift(...page.turns);
    c.older = page.older;
  }
  return true;
}

export function matchTurn(turns: Turn[], query: string, after = -1) {
  const needle = query.trim().toLowerCase();
  return turns.find((t) => t.index > after && t.parts.some((p) => p.kind === 'text' && p.text.toLowerCase().includes(needle)))?.index;
}

function compensate(scroller: HTMLElement, before: number, after: number) {
  scroller.scrollTop += after - before;
}

type Row = { el: HTMLElement; draw: () => HTMLElement; mounted: boolean };

/** One direct flex child per settled turn. The live slot is outside this window. */
export class HistoryWindow {
  private rows = new Map<number, Row>();
  private heights = new Map<number, number>();
  expanded = false;

  constructor(private scroller: HTMLElement) {
    scroller.style.overflowAnchor = 'none';
  }

  anchor() {
    const top = this.scroller.getBoundingClientRect().top;
    for (const [index, { el }] of this.rows) {
      const rect = el.getBoundingClientRect();
      if (rect.bottom > top) return { index, top: rect.top };
    }
    return null;
  }

  restore(anchor: ReturnType<HistoryWindow['anchor']>) {
    const row = anchor && this.rows.get(anchor.index);
    if (row) compensate(this.scroller, anchor.top, row.el.getBoundingClientRect().top);
  }

  private spacer(index: number) {
    const el = document.createElement('div');
    el.style.height = `${this.heights.get(index) ?? 128}px`;
    return el;
  }

  render(turns: Turn[], draw: (i: number, last?: HTMLElement) => HTMLElement, focus: number, reuse: boolean) {
    const old = this.rows;
    this.rows = new Map();
    return turns.map((turn, i) => {
      const index = turn.index;
      const previous = reuse && old.get(index);
      const mounted = this.expanded || Math.abs(i - focus) <= 14 || !!old.get(index)?.el.querySelector?.('.edit-box');
      const el = previous ? previous.el : mounted ? draw(i, old.get(index)?.el) : this.spacer(index);
      this.rows.set(index, { el, mounted: previous ? previous.mounted : mounted, draw: () => draw(i) });
      return el;
    });
  }

  reveal(index: number) {
    const row = this.rows.get(index);
    if (!row) return false;
    if (!row.mounted) {
      const el = row.draw();
      row.el.replaceWith(el);
      row.el = el;
      row.mounted = true;
    }
    return true;
  }

  update() {
    if (this.expanded || !this.rows.size) return;
    const { top, bottom } = this.scroller.getBoundingClientRect();
    const anchor = this.anchor();
    const selection = document.getSelection();
    const changes: (() => void)[] = [];
    for (const [index, row] of this.rows) {
      const rect = row.el.getBoundingClientRect();
      if (rect.bottom >= top - 850 && rect.top <= bottom + 850) {
        if (!row.mounted) changes.push(() => this.reveal(index));
      } else if (row.mounted && (rect.bottom < top - 1600 || rect.top > bottom + 1600)) {
        if (row.el.contains(document.activeElement) || row.el.querySelector('.edit-box, details[open], iframe, video, audio') || selection?.containsNode(row.el, true)) continue;
        this.heights.set(index, rect.height);
        changes.push(() => {
          const el = this.spacer(index);
          row.el.replaceWith(el);
          row.el = el;
          row.mounted = false;
        });
      }
    }
    if (!changes.length) return;
    changes.forEach((change) => change());
    this.restore(anchor);
  }
}
