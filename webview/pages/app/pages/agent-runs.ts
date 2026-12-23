/**
 * The runs on an agent's page (R6.20, after Raycast Agents): each of its chats, and under it a bar
 * with where it ran, its model and its effort, and beside them what the run made. A routine that
 * ran several times in one chat has a bar per run, each with what that run recorded (R6.20b); what
 * else the chat holds keeps a bar of its own. A result opens beside its chat, and Back returns to
 * its button. `agent-runs-model.ts` and `agent-runs-recorded-model.ts` decide what the bars say.
 */
import { listen } from '../../../shared/tauri';
import type { ConversationSummary, GalleryItem, RoutineResults, RunStart } from '../core/generated/ipc';
import { call } from '../core/call';
import { timeLabel } from '../core/clock';
import { navigate, state } from '../core/state';
import { openArtifact } from '../canvas/artifact-panel';
import { THINKING } from '../chat/composer/modes';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { runBar, type RunPlace } from './agent-runs-model';
import {
  agentRecordedFocusKey,
  type AgentRecordedReturnTarget,
  type AgentRecordedRun,
  agentRecordedToggleKey,
  AgentRecordedVisitStore,
  clearAgentRecordedReturn,
  groupRecordedAgentRuns,
  MAX_AGENT_RUN_CHATS,
  rememberAgentRecordedActivation,
  toggleAgentRecordedRun,
} from './agent-runs-recorded-model';
import { modelName } from '../core/models';
import { PLACE } from './activity';
import { openRecordedTarget } from './recorded-navigation';
import { COMPACT_ROUTINE_OUTPUT_LIMIT, titleOrdinals } from './recorded-results-model';
import { outputKey, recordedItem, resultStrip, type StripItem } from './result-strip';
import { ReturnFocus } from './return-focus';

const PLACE_ICON: Record<RunPlace, string> = { computer: 'monitor', machine: 'globe', worktree: 'branch' };

const visits = new AgentRecordedVisitStore();

/** The key of a chat's own row, and of the bar of what its recorded runs do not list. */
const chatKey = (chat: string) => `chat:${chat}`;

export class AgentRuns {
  readonly el = h('div', { class: 'run-list' });
  /** What is expanded, and what Back returns to, belong to this history entry. */
  private readonly entry = state.view;
  private now = visits.get(this.entry);
  private items: GalleryItem[] = [];
  private recorded: RoutineResults[] = [];
  /** The chats the reads were made for; `null` until the first one. */
  private readFor: string | null = null;
  private request = 0;
  private loading = false;
  private chats: readonly ConversationSummary[] = [];
  private empty = '';
  private back = new ReturnFocus<AgentRecordedReturnTarget>(
    this.now.returnTarget,
    (target) => {
      if (this.loading) return false;
      this.focus(target, false);
      return true;
    },
    () => this.keep(clearAgentRecordedReturn(this.now))
  );
  /** A run that ends adds its results, here in a chat already on the page too. */
  private unlisten = listen('chat://scheduled-runs', () => void this.read());

  constructor(private agentId: string) {}

  dispose() {
    this.request += 1;
    this.back.stop();
    void this.unlisten.then((stop) => stop());
  }

  /** Draws the agent's latest `chats`, or `empty` when it has none. */
  update(chats: readonly ConversationSummary[], empty: string) {
    this.chats = chats.slice(0, MAX_AGENT_RUN_CHATS);
    this.empty = empty;
    const key = this.chats
      .map((chat) => chat.id)
      .sort()
      .join('\n');
    if (key !== this.readFor) {
      this.readFor = key;
      void this.read();
    }
    this.draw();
  }

  private async read() {
    const request = ++this.request;
    this.loading = true;
    const chats = this.chats.map((chat) => chat.id);
    const [recorded, items] = await Promise.all([chats.length ? call<RoutineResults[]>('list_agent_run_outputs', { agent: this.agentId, chats }).catch(() => []) : [], call<GalleryItem[]>('chat_gallery').catch(() => [])]);
    if (request !== this.request) return;
    this.loading = false;
    this.recorded = recorded;
    this.items = items;
    this.draw();
  }

  private draw() {
    const focused = this.focused();
    // Grouped again on every draw: a chat that became confidential loses its bars at once.
    const groups = groupRecordedAgentRuns(this.agentId, this.chats, this.recorded);
    clear(this.el, this.chats.length ? this.chats.map((chat, i) => this.chatRuns(chat, groups[i]!.runs)) : h('p', { class: 'muted empty-line' }, this.empty));
    if (focused) {
      this.back.stop();
      this.focus(focused, true);
    } else this.back.drawn();
  }

  /** One chat: its row, a bar for each recorded run, and one for what else is in it. */
  private chatRuns(chat: ConversationSummary, runs: readonly AgentRecordedRun[]): HTMLElement {
    const key = chatKey(chat.id);
    const listed = new Set(runs.flatMap((run) => run.outputs.map((view) => view.output.artifactId)));
    const { start, shown, more } = runBar(chat, this.agentId, chat.confidential ? [] : this.items, chat.taskId || runs.length ? { listed } : undefined);
    const outputs = [...shown, ...more];
    const ordinals = titleOrdinals(outputs);
    const rest = outputs.map(
      (o, i): StripItem => ({
        key: o.id,
        title: o.title,
        ordinal: ordinals[i]!,
        type: o.type,
        // Only a recorded run has a report; here the newest document just comes first.
        report: false,
        open: () => {
          this.opening({ runKey: key, chatId: chat.id, resultKey: o.id });
          navigate({ kind: 'chat', id: chat.id });
          // The chat view attaches its panel when it is drawn, on the next frame.
          requestAnimationFrame(() => requestAnimationFrame(() => void openArtifact(o.id)));
        },
      })
    );
    return h(
      'div',
      { class: 'run-item', 'data-run-chat': chat.id },
      h(
        'button',
        {
          class: 'run-row',
          'data-result-key': key,
          on: {
            click: () => {
              this.opening({ runKey: key, chatId: chat.id, resultKey: key });
              navigate({ kind: 'chat', id: chat.id });
            },
          },
        },
        chat.unread ? h('span', { class: 'unread-dot' }) : icon(chat.taskId ? 'clock' : 'chat', 15),
        h('span', { class: 'run-title' }, chat.confidential ? 'Confidential chat' : chat.title),
        h('span', { class: 'muted' }, chat.taskId ? 'Scheduled run' : 'Chat'),
        h('span', { class: 'muted' }, timeLabel(chat.updatedAt))
      ),
      runs.map((run) =>
        this.bar(
          run.key,
          chat.id,
          run.start,
          run.start.agentRun.startedAt,
          run.outputs.map((view) => recordedItem(view, () => this.open(run, view)))
        )
      ),
      // With recorded runs, the chat's own start is one of theirs.
      (rest.length > 0 || (start && !runs.length)) && this.bar(key, chat.id, runs.length ? 'rest' : start, null, rest)
    );
  }

  private bar(key: string, chatId: string, start: Pick<RunStart, 'place' | 'model' | 'effort'> | 'rest' | undefined, at: string | null, items: StripItem[]): HTMLElement {
    const expanded = this.now.expanded.includes(key);
    const toggle = agentRecordedToggleKey(key);
    return h(
      'div',
      { class: 'run-bar', 'data-run-key': key },
      start === 'rest' ? h('div', { class: 'run-meta muted' }, 'Also in this chat') : start && this.meta(start, at),
      items.length
        ? resultStrip(items, {
            key: toggle,
            expanded,
            toggle: () => {
              this.keep(toggleAgentRecordedRun(this.now, key));
              this.draw();
              // On to the first file it revealed, or back on the button that hid them.
              const next = expanded ? toggle : items[COMPACT_ROUTINE_OUTPUT_LIMIT]!.key;
              this.focus({ runKey: key, chatId, resultKey: next }, true);
            },
          })
        : null
    );
  }

  private meta(start: Pick<RunStart, 'place' | 'model' | 'effort'>, at: string | null): HTMLElement {
    const effort = THINKING[start.effort];
    return h(
      'div',
      { class: 'run-meta muted' },
      at && h('span', {}, timeLabel(at)),
      h('span', { title: 'Where it runs' }, icon(PLACE_ICON[start.place], 13), PLACE[start.place]),
      h('span', { class: 'no-translate', title: 'Model' }, modelName(start.model)),
      effort && h('span', { title: effort.desc }, icon(effort.icon, 13), effort.label)
    );
  }

  private open(run: AgentRecordedRun, view: AgentRecordedRun['outputs'][number]) {
    const { agentId, taskId, chatId, runId } = run.identity;
    const { artifactId, versionId, report } = view.output;
    this.opening({ runKey: run.key, chatId, resultKey: outputKey(view) });
    void openRecordedTarget({ agent: agentId, task: taskId, chat: chatId, run: runId, artifactId, versionId, report });
  }

  private opening(target: AgentRecordedReturnTarget) {
    this.back.stop();
    this.keep(rememberAgentRecordedActivation(this.now, target.runKey, target.chatId, target.resultKey));
  }

  private keep(next: typeof this.now) {
    this.now = next;
    visits.set(this.entry, next);
  }

  /** Focuses the same control of the same run, else its disclosure, else its chat's row. */
  private focus(target: AgentRecordedReturnTarget, preventScroll: boolean) {
    const chat = this.el.querySelector(`[data-run-chat="${CSS.escape(target.chatId)}"]`);
    if (!chat) return;
    const inBar = [...chat.querySelectorAll<HTMLElement>(`[data-run-key="${CSS.escape(target.runKey)}"] [data-result-key]`)];
    const key = agentRecordedFocusKey(
      target.resultKey,
      inBar.map((el) => el.dataset.resultKey!),
      agentRecordedToggleKey(target.runKey)
    );
    const control = inBar.find((el) => el.dataset.resultKey === key) ?? chat.querySelector<HTMLElement>('.run-row');
    control?.focus({ preventScroll });
  }

  private focused(): AgentRecordedReturnTarget | null {
    const active = document.activeElement;
    if (!(active instanceof HTMLElement) || !this.el.contains(active) || !active.dataset.resultKey) return null;
    const chatId = active.closest<HTMLElement>('[data-run-chat]')?.dataset.runChat;
    const runKey = active.closest<HTMLElement>('[data-run-key]')?.dataset.runKey;
    return chatId ? { chatId, runKey: runKey ?? chatKey(chatId), resultKey: active.dataset.resultKey } : null;
  }
}
