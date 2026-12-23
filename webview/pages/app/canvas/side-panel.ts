/**
 * The side panel beside the conversation: what is open there, as tabs, with a split view. The
 * open chat registers where the panel goes.
 */
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { changed, state } from '../core/state';

/**
 * The side panel, as in Vibe: an app opens beside the conversation instead of inside it. The
 * open chat registers where the panel goes; cards showing the open app turn compact.
 */
type PanelHost = (content: HTMLElement | null) => void;
let panelHost: PanelHost | null = null;
let panelId: string | null = null;

/** The id of what is open in front, if anything. */
export function openPanelId(): string | null {
  return panelId;
}
/** What is open in the side panel, as tabs (Vibe opens several canvases as tabs). */
let tabs: { id: string; title: string; content: HTMLElement }[] = [];
/** Split panes: the tab shown beside the active one, when split. */
let splitId: string | null = null;

export function setPanelHost(host: PanelHost | null) {
  panelHost = host;
  panelId = null;
  splitId = null;
  tabs = [];
  makeRoom();
}

/** In a window narrower than this, the sidebar folds to its icons while the panel is open. */
const ROOMY_PX = 1200;
/** The panel folded the sidebar, and unfolds it when it closes. */
let folded = false;

/** Leaves the chat and the panel room to read; a sidebar the person opens meanwhile stays open. */
export function makeRoom() {
  const open = panelHost !== null && panelId !== null;
  if (open ? folded || state.sidebarCollapsed || innerWidth >= ROOMY_PX : !folded) return;
  folded = open;
  state.sidebarCollapsed = open;
  changed();
}

function markOpen() {
  document.querySelectorAll<HTMLElement>('.app-card[data-canvas]').forEach((card) => card.classList.toggle('compact', card.dataset.canvas === panelId));
}

/** Draws the active tab, with the tab strip when more than one thing is open. */
function showPanel() {
  if (!panelHost) return;
  makeRoom();
  const active = tabs.find((t) => t.id === panelId);
  if (!active) {
    panelHost(null);
    markOpen();
    return;
  }
  const beside = splitId && splitId !== panelId ? tabs.find((t) => t.id === splitId) : undefined;
  if (!beside) splitId = null;
  const splitBtn = h('button', { class: `panel-tab panel-split-btn${beside ? ' active' : ''}`, title: beside ? 'Show one tab' : 'Split: show two tabs side by side' }, icon('columns', 14));
  splitBtn.addEventListener('click', () => {
    // Beside the active tab goes the one used before it.
    splitId = beside ? null : (tabs.filter((t) => t.id !== panelId).pop()?.id ?? null);
    showPanel();
  });
  const strip =
    tabs.length > 1
      ? h(
          'div',
          { class: 'panel-tabs' },
          tabs.map((t) => {
            const close = h('span', { class: 'panel-tab-close app-text', title: 'Close tab' }, icon('close', 12));
            const appTitle = t.id.startsWith('outputs:') || t.id.startsWith('sources:');
            close.addEventListener('click', (e) => {
              e.stopPropagation();
              closeTab(t.id);
            });
            const where = t.id === panelId ? ' active' : t.id === splitId ? ' beside' : '';
            return h(
              'button',
              {
                class: `panel-tab${where}${appTitle ? '' : ' no-translate'}`,
                title: t.title,
                on: {
                  click: () => {
                    // Split: a tab clicked goes in the pane it is not already in.
                    if (splitId && t.id !== panelId && t.id !== splitId) splitId = t.id;
                    else if (t.id === splitId) [panelId, splitId] = [splitId, panelId];
                    else panelId = t.id;
                    showPanel();
                  },
                },
              },
              h('span', { class: 'panel-tab-title' }, t.title),
              close
            );
          }),
          h('span', { class: 'spacer' }),
          splitBtn
        )
      : null;
  const body = beside ? h('div', { class: 'panel-split' }, h('div', { class: 'panel-pane' }, active.content), h('div', { class: 'panel-pane' }, beside.content)) : active.content;
  panelHost(h('div', { class: `panel-shell${beside ? ' split' : ''}` }, strip, body));
  document.querySelector('.chat')?.classList.toggle('panel-split-wide', Boolean(beside));
  markOpen();
}

function closeTab(id: string) {
  const i = tabs.findIndex((t) => t.id === id);
  if (i < 0) return;
  tabs.splice(i, 1);
  if (splitId === id) splitId = null;
  if (panelId === id) {
    panelId = splitId ?? tabs[Math.min(i, tabs.length - 1)]?.id ?? null;
    if (panelId === splitId) splitId = null;
  }
  showPanel();
}

/** Whether a chat is showing, with a side panel to open things in. */
export function hasPanel(): boolean {
  return panelHost !== null;
}

/** Shows `content` in the side panel as a tab; `id` marks what is open there. */
export function openSidePanel(id: string, content: HTMLElement, title = 'Panel') {
  if (!panelHost) return;
  const existing = tabs.find((t) => t.id === id);
  if (existing) existing.content = content;
  else tabs.push({ id, title, content });
  panelId = id;
  showPanel();
}

/** Closes tab `id` if it is open; the panel closes with the last one. */
export function closeSidePanelTab(id: string) {
  closeTab(id);
}

/** Closes the tab in front; the panel closes with the last one. */
export function closePanel() {
  if (panelId) closeTab(panelId);
  else showPanel();
}
