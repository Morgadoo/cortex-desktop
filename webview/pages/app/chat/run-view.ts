/**
 * A run started outside the window (R6.25), read-only: what `cortex-desktop -p` or the terminal
 * chat streams, drawn by the same `LiveTurnView` a chat's reply uses. Its events arrive on
 * `chat://event` as the conversation `run:<id>` (the app follows the live-run registry); a view
 * opened after the run started first reads everything it streamed so far. There is no message
 * box and no button: following is all the window does here (control is R13.13).
 */
import type { ChatEvent } from '../core/api';
import type { LiveRun } from '../core/generated/ipc';
import { applyEvent, state } from '../core/state';
import { invoke } from '../core/call';
import { daysAgo, timeLabel } from '../core/clock';
import { h, clear } from '../ui/h';
import { icon } from '../ui/icons';
import { LiveTurnView } from './live-turn';
import { modelName, NOTE, SOURCE } from '../pages/activity';
import { outsideRows } from '../pages/activity-model';

/** The conversation the page keeps an outside run's stream under. */
export function runConversation(id: string): string {
  return `run:${id}`;
}

export class RunView {
  readonly el = h('div', { class: 'chat run-view' });
  readonly key: string;
  private header = h('header', { class: 'chat-header run-header' });
  private body = h('div', { class: 'transcript' });
  private liveView: LiveTurnView | null = null;
  /** The whole stream so far was read (or is being read) from the registry. */
  private loaded = false;

  constructor(private readonly id: string) {
    this.key = `run:${id}`;
    this.el.append(this.header, h('div', { class: 'chat-scroll' }, h('div', { class: 'chat-column' }, this.body)));
    void this.load();
    this.update();
  }

  private run(): LiveRun | undefined {
    return state.liveRuns.find((r) => r.id === this.id);
  }

  /** What the run streamed before this view (or this window) heard of it. */
  private async load() {
    const conversation = runConversation(this.id);
    if (state.live.get(conversation)?.seenStart) {
      this.loaded = true;
      return;
    }
    const events = await invoke<ChatEvent[]>('chat_live_run_events', { id: this.id }).catch(() => [] as ChatEvent[]);
    if (events.length) {
      state.live.delete(conversation);
      for (const e of events) applyEvent(e);
    }
    this.loaded = true;
    this.update();
  }

  update() {
    this.renderHeader();
    this.patch();
  }

  updateLive(ids: Set<string>) {
    if (ids.has(runConversation(this.id))) this.patch();
  }

  private renderHeader() {
    const run = this.run();
    if (!run) {
      clear(this.header, h('div', { class: 'run-title' }, h('strong', {}, 'This run is no longer here')));
      return;
    }
    const row = outsideRows([run], Date.now());
    const r = row.working[0] ?? row.done[0]!;
    const source = SOURCE[r.source];
    const when = r.kind === 'running' ? `${timeLabel(Date.parse(run.startedAt))}` : `${daysAgo(r.at)} ${timeLabel(r.at)}`;
    const status = r.note ? NOTE[r.note] : r.kind === 'running' ? 'Working' : r.kind === 'failed' ? 'Failed' : 'Finished';
    this.el.classList.toggle('ended', r.kind !== 'running');
    clear(
      this.header,
      h('span', { class: 'activity-icon', title: source.label }, icon(source.icon, 16)),
      h(
        'div',
        { class: 'run-title' },
        h('strong', { class: run.title ? 'no-translate' : '' }, run.title === '' ? 'Untitled run' : run.title),
        h('div', { class: 'activity-meta muted' }, h('span', {}, source.label), run.model ? h('span', { class: 'no-translate' }, modelName(run.model)) : null, h('span', { class: `run-status ${r.kind}` }, status), h('span', {}, when))
      ),
      h('span', { class: 'run-readonly', title: 'Started outside the app. Follow it here; stop it where it runs.' }, icon('eye', 14), 'Read only')
    );
  }

  private patch() {
    const live = state.live.get(runConversation(this.id));
    if (!live) {
      this.liveView = null;
      clear(this.body, this.loaded ? h('p', { class: 'muted run-empty' }, this.run()?.state === 'running' ? 'Waiting for the first words…' : 'This run kept no record of its steps.') : null);
      return;
    }
    if (this.liveView?.turn !== live) {
      this.liveView = new LiveTurnView(runConversation(this.id), live);
      clear(this.body, this.liveView.el);
    }
    this.liveView.update();
  }
}
