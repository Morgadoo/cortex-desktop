/**
 * A run started outside the window (R6.25): what `cortex-desktop -p` or the terminal
 * chat streams, drawn by the same `LiveTurnView` a chat's reply uses. Its events arrive on
 * `chat://event` as the conversation `run:<id>` (the app follows the live-run registry); a view
 * opened after the run started first reads everything it streamed so far.
 */
import type { ChatEvent } from '../core/api';
import type { LiveRun, RunControl } from '../core/generated/ipc';
import { approveOutsideRuns } from '../core/prefs';
import { applyEvent, endSteps, state } from '../core/state';
import { invoke, reported, shown } from '../core/call';
import { daysAgo, timeLabel } from '../core/clock';
import { h, clear } from '../ui/h';
import { icon } from '../ui/icons';
import { LiveTurnView } from './live-turn';
import { NOTE, SOURCE } from '../pages/activity';
import { modelName } from '../core/models';
import { controllable, outsideCard, outsideRows } from '../pages/activity-model';

/** The conversation the page keeps an outside run's stream under. */
export function runConversation(id: string): string {
  return `run:${id}`;
}

export class RunView {
  readonly el = h('div', { class: 'chat run-view' });
  readonly key: string;
  private header = h('header', { class: 'chat-header run-header' });
  private body = h('div', { class: 'transcript' });
  private controls = h('div', { class: 'run-controls' });
  private card = h('div', { class: 'run-approval' });
  private input = h('input', { class: 'input', placeholder: 'Write to the agent', 'aria-label': 'Write to the agent', maxlength: 4096 });
  private currentCard = '';
  private liveView: LiveTurnView | null = null;
  /** The whole stream so far was read (or is being read) from the registry. */
  private loaded = false;

  constructor(private readonly id: string) {
    this.key = `run:${id}`;
    this.el.append(this.header, h('div', { class: 'chat-scroll' }, h('div', { class: 'chat-column' }, this.body)), this.card, this.controls);
    void this.load();
    this.update();
  }

  private run(): LiveRun | undefined {
    return state.liveRuns.find((r) => r.id === this.id);
  }

  /** What the run streamed before this view (or this window) heard of it. */
  private async load() {
    const conversation = runConversation(this.id);
    const before = state.live.get(conversation);
    if (before?.seenStart) {
      this.loaded = true;
      return;
    }
    const events = await invoke<ChatEvent[]>('chat_live_run_events', { id: this.id }).catch(() => [] as ChatEvent[]);
    if (events.length && state.live.get(conversation) === before && !before?.ended) {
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
    this.renderControls(run);
    if (!run) {
      clear(this.header, h('div', { class: 'run-title' }, h('strong', { class: 'app-text' }, 'This run is no longer here')));
      return;
    }
    const row = outsideRows([run], Date.now());
    const r = row.working[0] ?? row.done[0]!;
    const source = SOURCE[r.source];
    const when = row.working.length ? [timeLabel(Date.parse(run.startedAt))] : [h('span', { class: 'app-text' }, daysAgo(r.at)), ' ', timeLabel(r.at)];
    const status = r.note ? NOTE[r.note] : r.kind === 'approval' ? 'Waiting for your approval' : r.kind === 'running' ? 'Working' : r.kind === 'failed' ? 'Failed' : 'Finished';
    this.el.classList.toggle('ended', !row.working.length);
    clear(
      this.header,
      h('span', { class: 'activity-icon', title: source.label }, icon(source.icon, 16)),
      h(
        'div',
        { class: 'run-title' },
        h('strong', { class: run.title ? 'no-translate' : 'app-text' }, run.title === '' ? 'Untitled run' : run.title),
        h(
          'div',
          { class: 'activity-meta muted' },
          h('span', { class: 'app-text' }, source.label),
          run.model ? h('span', { class: 'no-translate' }, modelName(run.model)) : null,
          h('span', { class: `run-status app-text ${r.kind}` }, status),
          h('span', {}, ...when)
        )
      ),
      run.decidedBy ? h('small', { class: 'muted' }, run.decidedBy === 'terminal' ? 'Decided in the terminal' : run.decidedBy === 'app' ? 'Decided in the app' : 'Timed out') : null,
      controllable(run)
        ? h('button', { class: 'btn btn-secondary btn-sm', on: { click: () => void this.send({ kind: 'stop' }).catch(shown) } }, icon('stop', 14), 'Stop')
        : h('span', { class: 'run-readonly', title: 'Started outside the app. Follow it here; stop it where it runs.' }, icon('eye', 14), 'Read only')
    );
  }

  private send(command: RunControl) {
    return reported(invoke('chat_live_run_control', { id: this.id, command }), () => 'This run is no longer available.');
  }

  private renderControls(run?: LiveRun) {
    if (!run || !controllable(run)) {
      clear(this.controls);
      clear(this.card);
      this.currentCard = '';
      return;
    }
    if (!this.controls.childElementCount) {
      const submit = async (kind: 'steer' | 'queue') => {
        const text = this.input.value;
        if (!text.trim() || this.input.disabled) return;
        this.input.disabled = true;
        try {
          await this.send({ kind, text });
          this.input.value = '';
        } finally {
          this.input.disabled = false;
        }
      };
      clear(
        this.controls,
        this.input,
        h('button', { class: 'btn btn-primary btn-sm', title: 'Send guidance to the running task', on: { click: () => void submit('steer').catch(shown) } }, icon('send', 14), 'Send guidance'),
        run.kind === 'chat' ? h('button', { class: 'btn btn-secondary btn-sm', on: { click: () => void submit('queue').catch(shown) } }, icon('clock', 14), 'Send next') : null
      );
    }
    const card = approveOutsideRuns.get() ? outsideCard(run) : null;
    if (this.currentCard === (card?.requestId ?? '')) return;
    this.currentCard = card?.requestId ?? '';
    clear(this.card);
    if (!card) return;
    const answer = (yes: boolean, always = false) => {
      const requestId = card.requestId;
      const buttons = this.card.querySelectorAll('button');
      for (const button of buttons) button.disabled = true;
      void this.send(yes ? { kind: 'approve', requestId, always } : { kind: 'deny', requestId }).catch(() => {
        for (const button of buttons) button.disabled = false;
      });
    };
    clear(
      this.card,
      h('strong', {}, icon('shield', 16), 'Needs your approval'),
      h('pre', { class: 'no-translate' }, [card.action, card.reason, card.arguments].filter(Boolean).join('\n')),
      h(
        'div',
        { class: 'run-actions' },
        h('button', { class: 'btn btn-secondary', on: { click: () => answer(false) } }, 'Decline'),
        card.repeatable ? h('button', { class: 'btn btn-secondary', on: { click: () => answer(true, true) } }, 'Allow for this run') : null,
        h('button', { class: 'btn btn-primary', on: { click: () => answer(true) } }, 'Allow once')
      )
    );
  }

  private patch() {
    const live = state.live.get(runConversation(this.id));
    if (!live) {
      this.liveView = null;
      clear(this.body, this.loaded ? h('p', { class: 'muted run-empty' }, this.run()?.state === 'running' ? 'Waiting for the first words…' : 'This run kept no record of its steps.') : null);
      return;
    }
    const run = this.run();
    if (run && (run.interrupted || run.state === 'done' || run.state === 'failed' || run.state === 'stopped')) endSteps(live);
    if (this.liveView?.turn !== live) {
      this.liveView = new LiveTurnView(runConversation(this.id), live);
      clear(this.body, this.liveView.el);
    }
    this.liveView.update();
  }
}
