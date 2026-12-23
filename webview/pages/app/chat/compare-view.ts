/** Comparing models side by side: one prompt, several answers, one kept. */
import { api, type Turn } from '../core/api';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { navigate, state, type LiveTurn } from '../core/state';
import { LiveTurnView } from './live-turn';
import { modelName } from '../core/models';
import { refreshConversations, setCompareModels } from './send';
import { renderApprovals, renderQuestion } from './approvals';
import { renderParts } from './transcript';
import { activity } from '../ui/activity';

/** One prompt answered by several models side by side; the user keeps the answer they prefer. */
export class CompareView {
  readonly el = h('div', { class: 'chat compare' });
  readonly key: string;
  private grid = h('div', { class: 'compare-grid' });
  private top = h('div', {});
  private saved = new Map<string, Turn | null>();
  /** Each streaming column's live view, kept across frames (two answers stream at once here). */
  private liveViews = new Map<string, LiveTurnView>();

  constructor(
    prompt: string,
    private columns: { id: string; model: string }[]
  ) {
    this.key = `compare:${columns.map((c) => c.id).join(',')}`;
    const discard = h('button', { class: 'btn btn-secondary' }, icon('trash', 15), 'Discard all');
    discard.addEventListener('click', async () => {
      await Promise.allSettled(this.columns.map((c) => api.deleteConversation(c.id)));
      navigate({ kind: 'home' });
    });
    this.el.append(
      h('header', { class: 'chat-header' }, h('span', { class: 'chat-title-static' }, `Comparing ${columns.length} models`), h('span', { class: 'spacer' }), discard),
      h('div', { class: 'chat-scroll' }, h('div', { class: 'compare-column-wrap' }, h('div', { class: 'turn turn-user' }, h('div', { class: 'bubble' }, prompt)), this.top, this.grid))
    );
    this.update();
  }

  private async load(id: string) {
    try {
      const conversation = await api.conversation(id);
      const last = [...conversation.turns].reverse().find((t) => t.role === 'assistant') ?? null;
      this.saved.set(id, last);
    } catch {
      this.saved.set(id, null);
    }
    this.render();
  }

  private async keep(id: string) {
    await api.keepConversation(id);
    await Promise.allSettled(this.columns.filter((c) => c.id !== id).map((c) => api.deleteConversation(c.id)));
    setCompareModels([]);
    await refreshConversations();
    navigate({ kind: 'chat', id });
  }

  private render() {
    // Approvals of no conversation on top; each column's own in that column only.
    clear(this.top, renderApprovals(null));
    clear(
      this.grid,
      this.columns.map((c) => {
        const live = state.live.get(c.id);
        const turn = this.saved.get(c.id);
        let body: HTMLElement | HTMLElement[];
        if (live) {
          body = [this.liveView(c.id, live).el];
          const approval = renderApprovals(c.id, false);
          if (approval) body.push(approval);
          if (live.question) body.push(renderQuestion(c.id, live.question));
        } else if (turn) {
          body = h('div', { class: 'turn turn-assistant' }, ...renderParts(turn.parts, false, `${c.id}:${turn.index}`));
        } else {
          if (!this.saved.has(c.id)) void this.load(c.id);
          body = h('div', { class: 'status-line' }, activity('thinking'), 'Waiting');
        }
        const done = !live && !!turn;
        const keep = h('button', { class: 'btn btn-primary', disabled: !done }, icon('check', 15), 'Keep this answer');
        keep.addEventListener('click', () => void this.keep(c.id));
        return h('section', { class: 'compare-col' }, h('div', { class: 'compare-head' }, h('strong', {}, modelName(c.model)), h('span', { class: 'spacer' }), keep), body);
      })
    );
  }

  /** The column's live view, brought up to date; a new turn gets a new one. */
  private liveView(id: string, live: LiveTurn): LiveTurnView {
    let view = this.liveViews.get(id);
    if (view?.turn !== live) {
      view = new LiveTurnView(id, live);
      this.liveViews.set(id, view);
    }
    view.update();
    return view;
  }

  update() {
    // A finished column reloads what was saved, so its final answer replaces the stream.
    for (const c of this.columns) {
      if (state.live.has(c.id)) this.saved.delete(c.id);
      else this.liveViews.delete(c.id);
    }
    this.render();
  }

  /** A streaming frame: only the live views of the columns that streamed. */
  updateLive(ids: Set<string>) {
    for (const c of this.columns) {
      const live = state.live.get(c.id);
      if (live && ids.has(c.id) && this.liveViews.get(c.id)?.turn === live) this.liveView(c.id, live);
      else if (ids.has(c.id)) return this.update();
    }
  }
}
