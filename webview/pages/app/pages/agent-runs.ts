/**
 * The runs on an agent's page (R6.20, after Raycast Agents): each of its chats, and under it a bar
 * with where it ran, its model and its effort, and beside them what the run made. A result opens
 * beside its chat, as the Activity's report does. More results open in the same row.
 * `agent-runs-model.ts` decides what the bar says.
 */
import type { Agent, ConversationSummary, GalleryItem } from '../core/generated/ipc';
import { call } from '../core/call';
import { timeLabel } from '../core/clock';
import { plural } from '../core/plural';
import { navigate } from '../core/state';
import { kindDef } from '../canvas/gallery-model';
import { openArtifact } from '../canvas/artifact-panel';
import { THINKING } from '../chat/composer/modes';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { runBar, type RunOutput, type RunPlace } from './agent-runs-model';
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

/** One run of the agent: its chat's row, and the bar of where, how and what it made. */
export function runItem(chat: ConversationSummary, agent: Agent, items: readonly GalleryItem[]): HTMLElement {
  const { start, shown, more } = runBar(chat, agent.id, chat.confidential ? [] : items);
  const effort = start && THINKING[start.effort];
  return h(
    'div',
    { class: 'run-item' },
    h(
      'button',
      { class: 'run-row', on: { click: () => navigate({ kind: 'chat', id: chat.id }) } },
      chat.unread ? h('span', { class: 'unread-dot' }) : icon(chat.taskId ? 'clock' : 'chat', 15),
      h('span', { class: 'run-title' }, chat.confidential ? 'Confidential chat' : chat.title),
      h('span', { class: 'muted' }, chat.taskId ? 'Scheduled run' : 'Chat'),
      h('span', { class: 'muted' }, timeLabel(chat.updatedAt))
    ),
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
