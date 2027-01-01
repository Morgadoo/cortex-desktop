import { api, type Conversation } from '../core/api';
import { replyPending, state } from '../core/state';
import { showAdvanced } from '../core/prefs';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { modal, toast } from '../ui/overlay';
import { turnFor } from './chat-citations';
import { HistoryWindow, matchTurn, readBack } from './history-window';
import { settledTurns } from './live-overlap';
import { editedRow } from './open-edits';
import { newestWork } from './simple-mode';
import { renderAssistantTurn, renderUnanswered, scrollToTurn, versionSwitcher } from './turn-actions';
import { followUpRow } from './turn-end';
import { renderUserTurn } from './user-turn';

/** Owns the settled transcript while ChatView manages the independent live slot. */
export class ChatHistory {
  private history: HistoryWindow;
  private loading?: Promise<boolean>;
  private pending = false;
  private from?: number;
  private advanced = showAdvanced.get();

  constructor(
    private id: string,
    private transcript: HTMLElement,
    scroller: HTMLElement,
    private current: () => Conversation | null,
    private ready: () => Promise<Conversation | undefined>,
    private refresh: () => Promise<Conversation | undefined>
  ) {
    this.history = new HistoryWindow(scroller);
    scroller.addEventListener('scroll', () => {
      this.history.update();
      const first = this.conversation?.turns[0]?.index;
      if (first && this.conversation?.older && scroller.scrollTop < 500 && !this.loading) void this.loadHistory((c) => c.turns[0]!.index < first);
    });
  }

  private get conversation() {
    return this.current();
  }
  get needsRedraw() {
    return replyPending(this.id) !== this.pending || this.liveFrom !== this.from || showAdvanced.get() !== this.advanced;
  }
  /** Where the live reply begins in the copy on screen, when that was read since the reply began. */
  private get liveFrom() {
    const live = state.live.get(this.id);
    return this.conversation?.running || live?.ended ? live?.from : undefined;
  }
  anchor() {
    return this.history.anchor();
  }

  /** What the last reply made to look at or open, unless it is open in the side panel. */
  lastMade(): HTMLElement | null {
    const last = this.conversation?.turns[this.conversation.turns.length - 1];
    if (last?.role !== 'assistant' || state.live.has(this.id)) return null;
    const made = this.transcript.querySelectorAll<HTMLElement>(`.turn[data-index="${last.index}"] .canvas-step:has(> .canvas-card:not(.compact), > .image-card)`);
    return made[made.length - 1] ?? null;
  }

  async loadHistory(reached: (c: Conversation) => boolean = () => false): Promise<boolean> {
    while (this.loading) if (!(await this.loading)) return false;
    const c = this.conversation;
    if (!c) return false;
    if (!c.older || reached(c)) return true;
    this.loading = this.prepend(c, reached)
      .catch(() => false)
      .finally(() => {
        this.loading = undefined;
      });
    return this.loading;
  }

  private async prepend(c: Conversation, reached: (c: Conversation) => boolean, retry = true): Promise<boolean> {
    // Stage pages separately: an interrupted search must not advance the displayed cursor.
    const staged = { ...c, turns: [...c.turns] };
    const same = await readBack(
      staged,
      (before) => api.historyPage(this.id, before),
      () => !this.transcript.isConnected || this.conversation !== c || reached(staged)
    );
    if (this.conversation !== c || !this.transcript.isConnected) return false;
    if (!same) {
      const fresh = retry && (await this.refresh());
      return fresh ? this.prepend(fresh, reached, false) : false;
    }
    c.turns = staged.turns.slice(0, (c.older ?? 0) - (staged.older ?? 0)).concat(c.turns);
    c.older = staged.older;
    this.renderTranscript(true);
    return true;
  }

  async expandHistory() {
    await this.ready();
    if (!(await this.loadHistory())) return false;
    const anchor = this.history.anchor();
    this.history.expanded = true;
    for (const turn of this.conversation!.turns) this.history.reveal(turn.index);
    this.history.restore(anchor);
    return true;
  }

  collapseHistory() {
    this.history.expanded = false;
    this.history.update();
  }

  reveal(index: number) {
    return this.history.reveal(index);
  }

  async jumpTo(index: number, exact = false) {
    await this.ready();
    if (!(await this.loadHistory((c) => c.turns[0]!.index <= index))) return false;
    const turns = this.conversation!.turns;
    const target = exact
      ? index
      : (turnFor(
          index,
          turns.map((t) => t.index)
        ) ?? turns[turns.length - 1]?.index);
    return target !== undefined && this.transcript.isConnected && scrollToTurn(target);
  }

  private lastFind = { query: '', index: -1 };

  async find(query: string, global = false) {
    await this.ready();
    if (!(await this.loadHistory())) return;
    const turns = this.conversation!.turns;
    const after = this.lastFind.query === query && !global ? this.lastFind.index : -1;
    const index = matchTurn(turns, query, after) ?? matchTurn(turns, query) ?? (global ? matchTurn(turns, query.split(/\s+/)[0]!) : undefined);
    if (index === undefined) {
      if (!global) toast('Nothing found.');
      return;
    }
    this.lastFind = { query, index };
    if (this.transcript.isConnected) scrollToTurn(index);
  }

  findDialog() {
    void modal((close) => {
      const input = h('input', { class: 'input', type: 'search', value: this.lastFind.query, 'aria-label': 'Search' });
      const submit = () => {
        const query = input.value.trim();
        if (!query) return;
        close();
        void this.find(query);
      };
      input.addEventListener('keydown', (e) => {
        if (e.key === 'Enter') {
          e.preventDefault();
          submit();
        }
      });
      return h('div', { class: 'dialog-small' }, h('h2', {}, 'Search'), input, h('div', { class: 'dialog-actions' }, h('button', { class: 'btn btn-primary', on: { click: submit } }, 'Search')));
    });
  }

  renderTranscript(reuse = false) {
    const c = this.conversation;
    if (!c) return;
    // A message just sent counts as answered: its turn is about to start.
    const running = replyPending(this.id);
    this.pending = running;
    this.advanced = showAdvanced.get();
    this.from = this.liveFrom;
    const turns = settledTurns(c.turns, this.from);
    const last = turns.length - 1;
    const divider = c.compactedBefore;
    const anchor = this.history.anchor();
    const focus = anchor ? turns.findIndex((t) => t.index === anchor.index) : -1;
    const rows = this.history.render(
      turns,
      (i) => {
        const turn = turns[i]!;
        const previous = turns[i - 1];
        const v = c.versions.find(
          (b) => (turn.role === 'user' && b.kind === 'prompt' && turn.index === b.from) || (turn.role === 'assistant' && b.kind === 'answer' && previous?.role === 'user' && (previous.index === b.from || previous.index + 1 === b.from))
        );
        const branch = v ? versionSwitcher(c.id, v) : null;
        return editedRow(c.id, turn) ?? (turn.role === 'user' ? renderUserTurn(turn, c.id, branch) : renderAssistantTurn(c, turn, i === last, running, branch));
      },
      focus < 0 ? last : focus,
      reuse
    );
    if (divider != null && (!c.older || turns[0]!.index <= divider)) {
      const at = turns.findIndex((t) => t.role === 'user' && t.index >= divider);
      if (at >= 0) rows.splice(at, 0, h('div', { class: 'compaction-divider' }, h('span', {}, icon('book', 14), 'Earlier messages are summarized for the model')));
    }
    if (reuse) {
      // Do not detach existing turns: preserve selection, editors and embedded content.
      this.transcript.querySelector('.compaction-divider')?.remove();
      for (let i = rows.length - 1; i >= 0; i--) {
        const row = rows[i]!;
        if (!row.parentElement) this.transcript.insertBefore(row, rows[i + 1] ?? this.transcript.firstChild);
      }
    } else {
      const unanswered = renderUnanswered(c, running);
      // Above a message just sent, as the engine saves them.
      if (unanswered && (turns[last]?.index ?? 0) < 0) rows.splice(-1, 0, unanswered);
      else if (unanswered) rows.push(unanswered);
      const below = !running && turns[last]?.role === 'assistant' && newestWork(turns[last].parts) && !c.interrupted ? followUpRow(c.id) : null;
      rows.push(...(below ? [below] : []));
      // One by one: the row of an open editor would lose the keyboard if it left the page.
      for (const old of [...this.transcript.children]) if (!rows.includes(old as HTMLElement)) old.remove();
      rows.forEach((row, i) => this.transcript.children[i] !== row && this.transcript.insertBefore(row, this.transcript.children[i] ?? null));
    }
    this.history.restore(anchor);
    if (anchor) this.history.update();
  }
}
