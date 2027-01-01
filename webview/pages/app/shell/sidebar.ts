/**
 * The sidebar: the navigation by pillars (Chat, Projects, Code, Agents), the list of the
 * pillar in use, the hubs (Library, Connections) and Settings at its foot, and the app menu.
 * What it shows under which conditions is decided in `core/pillars.ts`.
 */
import { popover } from '../ui/overlay';
import { newAgent, orgOrder } from '../pages/agent-actions';
import { agentName, avatar } from '../pages/agent-list';
import { agentDrop } from '../pages/agent-files';
import { back, forward, type Page } from '../core/state';
import { grouped, listScope, projectLabel, projectRuns } from '../core/project-owners';
import { isLibraryPage, navEntries, type BottomEntry, type Pillar } from '../core/pillars';
import { menuKey } from '../ui/menu-keys';
import { call, shown } from '../core/call';
import { openAbout } from './about';
import { openWhatsNew, renderFooter } from './footer';
import { renderConversations } from './chat-list';
import { renderCodeList } from './code-list';
import { renderProjects } from './projects';
import { navConditions, newChat, openPillar, sidebar } from './nav';
import { openSearchMode } from '../chat/searchmode';
import { h } from '../ui/h';
import { KeptRow, Rows } from '../ui/kept-row';
import { indicatorStyle } from '../ui/activity';
import { icon } from '../ui/icons';
import { openSettings } from '../settings/index';
import { changed, navigate, state } from '../core/state';
import { openLibrary } from '../core/library';
import { openConnections } from '../core/connections';
import { openSearch } from './search';
import { chatRow, sectionHeading } from './nav';
import { needsYouNow } from '../pages/activity';
import { needsYouTitle } from '../core/work-state';
import { outsideWorking } from '../pages/activity-model';
import { showOutsideRuns } from '../core/prefs';
import { plural } from '../core/plural';
import { navigationOrder } from './sidebar-drag';

const order = navigationOrder();

function navigationMenu(e: MouseEvent) {
  e.preventDefault();
  const anchor = (e.target as Element).closest<HTMLElement>('[data-nav]') ?? (e.currentTarget as HTMLElement);
  const reset = () => {
    close();
    anchor.focus();
    order.reset();
    renderSidebar();
  };
  const close = popover(anchor, h('div', { class: 'menu' }, h('button', { class: 'menu-item', on: { click: reset } }, 'Reset order')));
}

// ---------------------------------------------------------------------------------------------
// Sidebar

/** `nav` names the entry, which stays while the sidebar is drawn again; `count`, when above 0, is its badge. */
function navItem(ic: string, label: string, active: boolean, onClick: () => void, nav?: string, count = 0): HTMLElement {
  return h('button', { class: `nav-link${active ? ' active' : ''}`, 'aria-current': active ? 'page' : undefined, 'data-nav': nav, on: { click: onClick } }, icon(ic, 18), h('span', { class: 'nav-label' }, label), needsYouBadge(count));
}

/**
 * The number of things waiting for the person's approval or answer (the Activity list's first
 * group, R6.18), agents', routines' and code tasks' alike; work to review or running is not
 * counted, so the number always means "Needs you".
 */
function needsYouBadge(count: number): HTMLElement | null {
  return count > 0 ? h('span', { class: 'nav-badge', title: needsYouTitle(count) }, String(count)) : null;
}

const PILLAR_ENTRY: Record<Pillar, { icon: string; label: string }> = {
  chat: { icon: 'chat', label: 'Chat' },
  projects: { icon: 'folder', label: 'Projects' },
  code: { icon: 'code', label: 'Code' },
  agents: { icon: 'user', label: 'Agents' },
};

const BOTTOM_ENTRY: Record<BottomEntry, { icon: string; label: string; open: () => void }> = {
  library: { icon: 'library', label: 'Library', open: () => openLibrary() },
  connections: { icon: 'plug', label: 'Connections', open: () => openConnections() },
  settings: { icon: 'settings', label: 'Settings', open: () => void openSettings() },
};

/**
 * ↑/↓/Home/End move between the navigation's entries (both lists, as one), as in a menu; Tab
 * still moves in and out. Escape and ←/→ are left to the page.
 */
function navKeys(e: KeyboardEvent) {
  const entries = [...sidebar.querySelectorAll<HTMLElement>('[data-nav]')];
  const index = entries.indexOf(document.activeElement as HTMLElement);
  if (index < 0 || e.key === 'Escape' || e.key === 'ArrowLeft' || e.key === 'ArrowRight') return;
  const action = menuKey(e.key, { index, count: entries.length, inSub: false, onSub: false, inText: false });
  if (action?.kind !== 'move') return;
  e.preventDefault();
  entries[action.index]?.focus();
}

/** The app menu at the top left (Vibe's hamburger menu): the app's own actions in one place. */
function openAppMenu(anchor: HTMLElement) {
  const item = (ic: Parameters<typeof icon>[0], label: string, keys: string | null, run: () => void) =>
    h(
      'button',
      {
        class: 'menu-item',
        on: {
          click: () => {
            close();
            run();
          },
        },
      },
      icon(ic, 16),
      h('span', { class: 'grow' }, label),
      keys ? h('small', { class: 'muted' }, keys) : null
    );
  const action = (name: string) => () => void call('app_menu_action', { action: name }).catch(shown);
  const close = popover(
    anchor,
    h(
      'div',
      { class: 'menu app-menu' },
      item('plus', 'New chat', 'Ctrl+N', newChat),
      item('search', 'Search chats and actions', 'Ctrl+K', openSearch),
      item('search', 'Search everything', 'Ctrl+Shift+F', () => openSearchMode()),
      h('div', { class: 'menu-sep' }),
      item('settings', 'Settings', 'Ctrl+,', () => void openSettings()),
      item('sparkle', "What's new", null, openWhatsNew),
      item('download', 'Check for updates', null, action('check-updates')),
      item('user', 'About Cortex', null, openAbout),
      h('div', { class: 'menu-sep' }),
      item('close', 'Quit', null, action('quit'))
    ),
    'below'
  );
}

// Restore the invoking Chat row even when opening it switched to another pillar.
const positions = new WeakMap<object, { top: number; chat?: string }>();
let rendered: typeof state.view | undefined;
sidebar.addEventListener(
  'click',
  (e) => {
    const row = (e.target as Element).closest<HTMLElement>('[data-chat-id]');
    if (row && rendered && state.pillar === 'chat') positions.set(rendered, { top: scroll.scrollTop, chat: row.dataset.chatId });
  },
  true
);
/** What is in the sidebar stays while it is drawn again: a reply that starts or ends draws it many times in a moment. */
const parts = new KeptRow(sidebar);
const scroll = h('div', { class: 'sidebar-scroll' });
let list = new KeptRow(scroll);
let listed = '';

export function renderSidebar() {
  const same = rendered === state.view;
  const saved = positions.get(state.view);
  rendered = state.view;
  draw();
  if (same) return;
  scroll.scrollTop = saved?.top ?? 0;
  // On another page only an entry of the navigation keeps the keyboard: from a chat's row it goes on to the message box.
  const at = document.activeElement as HTMLElement | null;
  if (at && sidebar.contains(at) && !at.dataset.nav) at.blur();
  if (saved?.chat) sidebar.querySelector<HTMLElement>(`[data-chat-id="${CSS.escape(saved.chat)}"] .chat-link-title`)?.focus({ preventScroll: true });
}

function draw() {
  document.body.classList.toggle('sidebar-collapsed', state.sidebarCollapsed);
  const v = state.view;
  const isPage = (page: Page) => v.kind === 'page' && v.page === page;
  const top = h(
    'div',
    { class: 'sidebar-top' },
    h('button', { class: 'icon-btn app-menu-btn', title: 'Menu', on: { click: (e: MouseEvent) => openAppMenu(e.currentTarget as HTMLElement) } }, icon('menu', 18)),
    h(
      'button',
      {
        class: 'icon-btn',
        title: 'Toggle sidebar',
        on: {
          click: () => {
            state.sidebarCollapsed = !state.sidebarCollapsed;
            changed();
          },
        },
      },
      icon('sidebar', 18)
    ),
    h('button', { class: 'icon-btn', title: 'Back', disabled: state.history.length === 0, on: { click: back } }, icon('back', 18)),
    h('button', { class: 'icon-btn', title: 'Forward', disabled: state.future.length === 0, on: { click: forward } }, icon('forward', 18)),
    h('span', { class: 'spacer' }),
    h('button', { class: 'icon-btn', title: 'Search chats (Ctrl+K)', on: { click: openSearch } }, icon('search', 18))
  );

  const entries = navEntries(navConditions(), state.pillar);
  // Seen from any pillar: the Agents entry carries the Activity list's count (R6.18).
  const needs = needsYouNow();
  // A pillar is the current place unless a page outside the pillars (Library's, Connections) is shown.
  const outside = isLibraryPage(v) || isPage('connections');
  // The board has its own current entry. Code always links to the unfiltered home.
  const pillarActive = (p: Pillar) => !outside && state.pillar === p && !(p === 'code' && v.kind === 'board');
  const bottomActive: Record<BottomEntry, boolean> = { library: isLibraryPage(v), connections: isPage('connections'), settings: false };
  const on = { keydown: navKeys, contextmenu: navigationMenu };
  const nav = h('nav', { class: 'nav sidebar-nav', 'aria-label': 'Main navigation', on });
  const hubs = h('nav', { class: 'nav sidebar-hubs', 'aria-label': 'Places', on });

  const entry = (ic: string, label: string, active: boolean, run: () => void, key: string) =>
    state.sidebarCollapsed
      ? h(
          'button',
          { class: `icon-btn${active ? ' active' : ''}`, title: label, 'aria-label': label, 'aria-current': active ? 'page' : undefined, 'data-nav': key, on: { click: run } },
          icon(ic, 18),
          key === 'agents' ? needsYouBadge(needs) : null
        )
      : navItem(ic, label, active, run, key, key === 'agents' ? needs : 0);
  nav.append(entry('plus', 'New Chat', false, newChat, 'new'), ...order.pillars(entries.pillars, (p) => entry(PILLAR_ENTRY[p].icon, PILLAR_ENTRY[p].label, pillarActive(p), () => openPillar(p), p), renderSidebar));
  hubs.append(...order.bottom(entries.bottom, (b) => entry(BOTTOM_ENTRY[b].icon, BOTTOM_ENTRY[b].label, bottomActive[b], BOTTOM_ENTRY[b].open, b), renderSidebar));
  if (state.sidebarCollapsed) {
    parts.update({ top, nav, spacer: h('span', { class: 'spacer' }), hubs });
    listed = '';
    return;
  }

  // Another list is made anew, and so are loaders of another kind or that stopped off the page.
  const wanted = [state.pillar, indicatorStyle()].join();
  if (listed !== wanted) {
    listed = wanted;
    list = new KeptRow(h('div', { class: `sidebar-section${state.pillar === 'code' ? ' code-list' : ''}` }));
    scroll.replaceChildren(list.el);
  }
  const rows = state.pillar === 'projects' ? renderProjects() : state.pillar === 'code' ? renderCodeList() : state.pillar === 'agents' ? renderAgents(isPage('scheduled'), isPage('activity'), needs) : renderConversations();
  list.update(rows.controls);
  parts.update({ top, nav, scroll: { fields: [], make: () => scroll }, hubs, foot: renderFooter() });
}

/** The Agents pillar's list: Activity with its count, Scheduled, and the agents in their organisation, each with its latest runs. */
function renderAgents(scheduledActive: boolean, activityActive: boolean, needs: number): Rows {
  const add = h('button', { class: 'icon-btn tiny', title: 'New agent', on: { click: () => void newAgent() } }, icon('plus', 15));
  const section = new Rows();
  section.append(sectionHeading('Agents', add));
  const activity = navItem('checklist', 'Activity', activityActive, () => navigate({ kind: 'page', page: 'activity' }), undefined, needs);
  // Runs started outside the window (R6.25) work there too: a quiet count beside the entry.
  const outside = showOutsideRuns.get() ? outsideWorking(state.liveRuns, Date.now()) : 0;
  if (outside && !needs) activity.append(h('span', { class: 'nav-running', title: plural(outside, { one: '{0} run started outside the app is working', other: '{0} runs started outside the app are working' }) }, String(outside)));
  section.append(activity);
  section.append(navItem('clock', 'Routines', scheduledActive, () => navigate({ kind: 'page', page: 'scheduled' })));
  if (!state.agents.length) section.append(h('p', { class: 'sidebar-empty' }, 'No agents yet'));
  for (const [p, agents] of grouped(orgOrder(state.agents), 'agentIds', listScope())) {
    section.append(h('div', { class: 'sidebar-date' }, projectLabel(p)));
    for (const agent of agents) {
      const active = (state.view.kind === 'agent' && state.view.id === agent.id) || (state.view.kind === 'home' && state.view.agentId === agent.id);
      const runs = (p ? projectRuns(p, state.conversations) : state.conversations).filter((c) => c.agentId === agent.id);
      const unread = runs.some((c) => c.unread);
      section.append(
        h(
          'div',
          { class: `conv-link project${active ? ' active' : ''}`, 'data-row': agent.id, on: { ...agentDrop(agent.id), click: () => navigate({ kind: 'agent', id: agent.id }) } },
          avatar(agent),
          h('span', { class: 'conv-title' }, ...agentName(agent)),
          unread ? h('span', { class: 'unread-dot' }) : null
        )
      );
      for (const c of runs.slice(0, 4)) section.append(chatRow(c, { nested: true }));
    }
  }
  return section;
}
