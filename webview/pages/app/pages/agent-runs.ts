/**
 * The runs on an agent's page (R6.20, after Raycast Agents): each of its chats, and under it a bar
 * with where it ran, its model and its effort, and beside them what the run made. A result opens
 * beside its chat, as the Activity's report does; more than a few, the rest are in Artifacts.
 * `agent-runs-model.ts` decides what the bar says.
 */
import type { Agent, ConversationSummary, GalleryItem } from '../core/generated/ipc';
import { call } from '../core/call';
import { timeLabel } from '../core/clock';
import { libraryView } from '../core/library';
import { plural } from '../core/plural';
import { navigate, state } from '../core/state';
import { kindDef, wantOrigin } from '../canvas/gallery-model';
import { openArtifact } from '../canvas/artifact-panel';
import { THINKING } from '../chat/composer/modes';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { MAX_OUTPUTS, runBar, type RunOutput, type RunPlace } from './agent-runs-model';
import { modelName, PLACE } from './activity';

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

function outputsOf(chat: ConversationSummary, agent: Agent, outputs: RunOutput[]): HTMLElement {
  const shown = outputs.slice(0, MAX_OUTPUTS);
  const rest = outputs.length - shown.length;
  return h(
    'div',
    { class: 'run-outputs' },
    ...shown.map((o) =>
      h('button', { class: 'run-output', title: o.report ? 'The run’s report' : kindDef(o.type).label, on: { click: () => openOutput(chat.id, o) } }, icon(kindDef(o.type).icon, 13), h('span', { class: 'no-translate' }, o.title))
    ),
    rest > 0
      ? h(
          'button',
          {
            class: 'run-output more',
            title: 'What its runs made: their reports, in Artifacts',
            on: {
              click: () => {
                wantOrigin(`agent:${agent.id}`);
                navigate(libraryView('artifacts'));
              },
            },
          },
          plural(rest, { one: '{0} more', other: '{0} more' })
        )
      : null
  );
}

/** One run of the agent: its chat's row, and the bar of where, how and what it made. */
export function runItem(chat: ConversationSummary, agent: Agent, items: readonly GalleryItem[]): HTMLElement {
  const task = chat.taskId ? state.scheduledTasks.find((t) => t.id === chat.taskId) : undefined;
  const bar = runBar(chat, agent, task, items);
  const effort = THINKING[bar.effort];
  return h(
    'div',
    { class: 'run-item' },
    h(
      'button',
      { class: 'run-row', on: { click: () => navigate({ kind: 'chat', id: chat.id }) } },
      chat.unread ? h('span', { class: 'unread-dot' }) : icon(chat.taskId ? 'clock' : 'chat', 15),
      h('span', { class: 'run-title' }, chat.title),
      h('span', { class: 'muted' }, chat.taskId ? 'Scheduled run' : 'Chat'),
      h('span', { class: 'muted' }, timeLabel(chat.updatedAt))
    ),
    h(
      'div',
      { class: 'run-bar' },
      h(
        'div',
        { class: 'run-meta muted' },
        h('span', { title: 'Where it runs' }, icon(PLACE_ICON[bar.place], 13), PLACE[bar.place]),
        bar.model ? h('span', { class: 'no-translate', title: 'Model' }, modelName(bar.model)) : null,
        h('span', { title: effort.desc }, icon(effort.icon, 13), effort.label)
      ),
      bar.outputs.length ? outputsOf(chat, agent, bar.outputs) : null
    )
  );
}
