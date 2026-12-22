/**
 * The runs on an agent's page (R6.20, after Raycast Agents): ordinary chat rows stay available,
 * while each recorded invocation gets its own bar with its recorded starting details and outputs.
 * The legacy gallery helpers remain for existing callers; AgentPage uses the recorded path.
 */
import type { Agent, ConversationSummary, GalleryItem, RoutineResults } from '../core/generated/ipc';
import { call, invoke } from '../core/call';
import { timeLabel } from '../core/clock';
import { plural } from '../core/plural';
import { navigate, state } from '../core/state';
import { kindDef } from '../canvas/gallery-model';
import { openArtifact } from '../canvas/artifact-panel';
import { THINKING } from '../chat/composer/modes';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { toast } from '../ui/overlay';
import { runBar, type RunOutput, type RunPlace } from './agent-runs-model';
import { modelName, PLACE } from './activity';
import { openRecordedTarget } from './recorded-navigation';
import { recordedOutputStrip } from './recorded-output-strip';
import type { RoutineOutputView } from './recorded-results-model';
import { agentRecordedToggleKey, MAX_AGENT_RUN_CHATS, type AgentRecordedRun } from './agent-runs-recorded-model';

const PLACE_ICON: Record<RunPlace, string> = { computer: 'monitor', machine: 'globe', worktree: 'branch' };

/** The gallery's items, read once for the page and again when it asks. */
export async function runItems(): Promise<GalleryItem[]> {
  return call<GalleryItem[]>('chat_gallery').catch(() => [] as GalleryItem[]);
}

function openOutput(chatId: string, output: RunOutput) {
  navigate({ kind: 'chat', id: chatId });
  // The chat view attaches its panel when it is drawn, on the next frame.
  requestAnimationFrame(() => requestAnimationFrame(() => void openArtifact(output.id)));
}

function outputsOf(chatId: string, shown: RunOutput[], more: RunOutput[]): HTMLElement {
  const button = (o: RunOutput) =>
    h('button', { class: 'run-output', title: o.report ? 'The run’s report' : kindDef(o.type).label, on: { click: () => openOutput(chatId, o) } }, icon(kindDef(o.type).icon, 13), h('span', { class: 'no-translate' }, o.title));
  const row = h('div', { class: 'run-outputs' }, shown.map(button));
  if (more.length) {
    const reveal = h('button', { class: 'run-output more' }, plural(more.length, { one: '{0} more', other: '{0} more' }));
    reveal.addEventListener('click', () => {
      const buttons = more.map(button);
      reveal.replaceWith(...buttons);
      buttons[0]?.focus();
    });
    row.append(reveal);
  }
  return row;
}

/** The ordinary chat row remains available independently of its recorded bars. */
export function chatRunRow(chat: ConversationSummary): HTMLElement {
  return h(
    'button',
    { class: 'run-row', 'data-chat-row': chat.id, on: { click: () => navigate({ kind: 'chat', id: chat.id }) } },
    chat.unread ? h('span', { class: 'unread-dot' }) : icon(chat.taskId ? 'clock' : 'chat', 15),
    h('span', { class: 'run-title' }, chat.confidential ? 'Confidential chat' : chat.title),
    h('span', { class: 'muted' }, chat.taskId ? 'Scheduled run' : 'Chat'),
    h('span', { class: 'muted' }, timeLabel(chat.updatedAt))
  );
}

/** One legacy gallery run of the agent, retained for callers of the old API. */
export function runItem(chat: ConversationSummary, agent: Agent, items: readonly GalleryItem[]): HTMLElement {
  const { start, shown, more } = runBar(chat, agent.id, chat.confidential ? [] : items);
  const effort = start && THINKING[start.effort];
  return h(
    'div',
    { class: 'run-item' },
    chatRunRow(chat),
    (start || shown.length > 0) &&
      h(
        'div',
        { class: 'run-bar' },
        start &&
          effort &&
          h(
            'div',
            { class: 'run-meta muted' },
            h('span', { title: 'Where it runs' }, icon(PLACE_ICON[start.place], 13), PLACE[start.place]),
            h('span', { class: 'no-translate', title: 'Model' }, modelName(start.model)),
            h('span', { title: effort.desc }, icon(effort.icon, 13), effort.label)
          ),
        shown.length ? outputsOf(chat.id, shown, more) : null
      )
  );
}

/** Load one bounded metadata pass; no gallery data is used as a fallback. */
export async function loadRecordedRunOutputs(agentId: string, chats: readonly ConversationSummary[]): Promise<RoutineResults[]> {
  const visible = chats.slice(0, MAX_AGENT_RUN_CHATS);
  if (!visible.length) return [];
  return invoke<RoutineResults[]>('list_agent_run_outputs', { agent: agentId, chats: visible.map((chat) => chat.id) });
}

export function openRecordedOutput(run: AgentRecordedRun, view: RoutineOutputView): void {
  const output = view.output;
  const sourceVisit = state.visit;
  void openRecordedTarget(
    {
      agent: run.identity.agentId,
      task: run.identity.taskId,
      chat: run.identity.chatId,
      run: run.identity.runId,
      artifactId: output.artifactId,
      versionId: output.versionId,
      report: output.report,
    },
    sourceVisit
  )
    .then((opened) => {
      if (!opened && state.visit === sourceVisit) toast('Activity history unavailable', 'error');
    })
    .catch(() => {
      if (state.visit === sourceVisit) toast('Activity history unavailable', 'error');
    });
}

export interface RecordedRunBarOptions {
  expanded?: boolean;
  onToggle?: (expanded: boolean) => void;
  onOpen?: (view: RoutineOutputView) => void;
}

/** One bar for one durable invocation, with its recorded starting values. */
export function recordedRunBar(run: AgentRecordedRun, options: RecordedRunBarOptions = {}): HTMLElement {
  const { start } = run;
  const effort = THINKING[start.effort];
  const bar = h('div', {
    class: 'run-bar recorded-run-bar',
    'data-run-key': run.key,
    'data-recorded-run-key': run.key,
    'data-chat-id': run.identity.chatId,
  });
  let expanded = options.expanded === true;
  let strip: HTMLElement | null = null;

  const paint = () => {
    const next = recordedOutputStrip(run.outputs, {
      compact: true,
      expanded,
      toggleKey: agentRecordedToggleKey(run.key),
      onOpen: (view) => (options.onOpen ? options.onOpen(view) : openRecordedOutput(run, view)),
      onToggle: () => {
        const hadFocus = strip?.contains(document.activeElement) ?? false;
        expanded = !expanded;
        options.onToggle?.(expanded);
        paint();
        if (hadFocus) strip?.querySelector<HTMLButtonElement>('.more')?.focus();
      },
    });
    if (strip) strip.replaceWith(next);
    else bar.append(next);
    strip = next;
  };

  bar.append(
    h(
      'div',
      { class: 'run-meta muted' },
      h('span', { title: 'Where it runs' }, icon(PLACE_ICON[start.place], 13), PLACE[start.place]),
      h('span', { class: 'no-translate', title: 'Model' }, modelName(start.model)),
      effort && h('span', { title: effort.desc }, icon(effort.icon, 13), effort.label),
      h('span', { class: 'no-translate' }, start.agentRun.agentName),
      h('span', {}, timeLabel(start.agentRun.startedAt))
    )
  );
  paint();
  return bar;
}

export interface RecordedChatRunsOptions {
  expanded: ReadonlySet<string>;
  onToggle: (run: AgentRecordedRun, expanded: boolean) => void;
  onOpen: (run: AgentRecordedRun, view: RoutineOutputView) => void;
}

/** Keep the chat row first, then render a separate bar for every invocation in it. */
export function recordedChatRuns(chat: ConversationSummary, runs: readonly AgentRecordedRun[], options?: RecordedChatRunsOptions): HTMLElement[] {
  return [
    h('div', { class: 'run-item', 'data-chat-id': chat.id }, chatRunRow(chat)),
    ...runs.map((run) =>
      h(
        'div',
        { class: 'run-item recorded-run-item', 'data-run-key': run.key },
        recordedRunBar(run, {
          expanded: options?.expanded.has(run.key) ?? false,
          onToggle: options ? (expanded) => options.onToggle(run, expanded) : undefined,
          onOpen: options ? (view) => options.onOpen(run, view) : undefined,
        })
      )
    ),
  ];
}
