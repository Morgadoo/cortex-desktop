/** What the shell's parts share: the sidebar element, starting a new chat, the Code entry's conditions, opening a pillar, and the sidebar's links and headings. */
import { composer } from '../chat/composer/index';
import { clearDraft, give } from '../chat/drafts';
import { conversationMenu } from '../chat/conversation-menu';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { changed, isWorking, navigate, state } from '../core/state';
import { codeSessionCount, pillarView, type NavConditions, type Pillar } from '../core/pillars';
import { programmer, showAdvanced } from '../core/prefs';
import { isWaiting } from '../chat/approval-scope';
import { activity } from '../ui/activity';

import { projectBadge, projectName } from '../ui/chat-project';
import { pressed } from '../ui/kept-row';
import type { ConversationSummary } from '../core/generated/ipc';
import { draggable, type sidebarOrder } from './sidebar-drag';

export const sidebar = h('aside', { class: 'sidebar' });

/**
 * The message box belongs to the new page at once. The page itself is drawn with the next frame, and
 * on a busy computer what is typed before that would land in the chat being left.
 */
function typeHere() {
  if (state.view.kind === 'home') composer.attach(null, composer.placeholder, state.view.agentId);
  setTimeout(() => composer.focus());
}

export function newChat() {
  navigate({ kind: 'home' });
  typeHere();
  clearDraft('home', composer);
}

/** What decides the Code entry, read once for the sidebar and Ctrl+K so the two always agree. */
export function navConditions(): NavConditions {
  return { advanced: showAdvanced.get(), programmer: programmer.get(), codeSessions: codeSessionCount(state.conversations) };
}

/**
 * A new chat for making an artifact (the gallery's Create menu): the canvas option, or image
 * creation, on, and a first sentence in the message box for the user to finish. Set once the
 * home view has attached the composer, which would otherwise bring back the home draft. With a
 * project (the Library scoped to one, R4.8) the chat starts in it.
 */
export function newChatFor(starter: string, mode: 'canvas' | 'image', projectId: string | null = null) {
  navigate(projectId ? { kind: 'home', projectId } : { kind: 'home' });
  requestAnimationFrame(() =>
    requestAnimationFrame(() => {
      if (mode === 'image') composer.setImage(composer.image ?? { shape: 'square', count: 1, template: null });
      else {
        composer.useCanvas = true;
        composer.renderChips();
      }
      give(composer, starter);
      composer.focus();
    })
  );
}

/** Opens a pillar's page; the sidebar then shows its list (`core/pillars.ts`). */
export function openPillar(pillar: Pillar) {
  navigate(pillarView(pillar));
  // A new chat or Code session is for typing in.
  if (pillar === 'chat' || pillar === 'code') typeHere();
}

export function sectionHeading(label: string, action?: HTMLElement): HTMLElement {
  return h('div', { class: 'section-heading' }, h('span', {}, label), action ?? null);
}

/**
 * A chat's row, made again only when something it shows is different. `order` is the list it can
 * be dragged in, and `title` what it is called where its own title must not show.
 */
export function chatRow(c: ConversationSummary, { nested = false, title = c.title, order }: { nested?: boolean; title?: string; order?: ReturnType<typeof sidebarOrder> } = {}) {
  const { id, pinned, unread } = c;
  const active = state.view.kind === 'chat' && state.view.id === id;
  const running = isWorking(id);
  // An approval waits in this chat; its card is drawn there only (`approval-scope.ts`).
  const waiting = isWaiting(state.approvals, id);
  // Hovering shows the title and how the conversation left off.
  const tip = c.preview && !c.confidential ? `${title}\n\n${c.preview}` : title;
  const project = nested ? null : c.projectId;
  const make = () => {
    const more = h('button', { class: 'icon-btn tiny row-more', title: 'More' }, icon('more', 16));
    more.onclick = (e) => {
      e.stopPropagation();
      conversationMenu(pressed(e), id, title, pinned);
    };
    const row = h(
      'div',
      { class: `conv-link${active ? ' active' : ''}${nested ? ' nested' : ''}`, 'data-chat-id': id, on: { click: () => navigate({ kind: 'chat', id }) }, title: tip },
      pinned ? icon('pin', 13) : null,
      h('button', { class: 'conv-title chat-link-title', dir: 'auto' }, title),
      projectBadge(project),
      unread ? h('span', { class: 'unread-dot' }) : null,
      running ? activity('task') : null,
      waiting ? h('span', { class: 'task-badge app-text needs', title: 'Waiting for you to approve a step.' }, 'Needs you') : null,
      more
    );
    return order ? draggable(row, { id, chat: id, order }, changed) : row;
  };
  return { key: [order?.group, id].join(), fields: [title, tip, pinned, unread, active, running, waiting, project && projectName(project)], make };
}
