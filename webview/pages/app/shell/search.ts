/**
 * The command palette (Ctrl+K, UX audit U2-11): one box that finds chats, projects, agents and
 * their tasks ("Run now"), pages, settings and actions, ranked by `palette-model.ts`, plus what was
 * said in chats (the local index). It is a list box the keyboard drives from the field: ↑ and ↓
 * move, Enter runs the row's action, Mod+Enter its second one, Esc clears the field, then closes.
 */
import { openSearchMode } from '../chat/searchmode';
import { api } from '../core/api';
import { openChatAt } from '../chat/turn-actions';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { modal, toast, undoToast } from '../ui/overlay';
import { openSettings } from '../settings/index';
import { SETTINGS, sectionDef } from '../settings/schema';
import { changed, navigate, state } from '../core/state';
import { openLibrary } from '../core/library';
import { openConnections } from '../core/connections';
import { navConditions, newChat, openPillar } from './nav';
import { palettePillars } from '../core/pillars';
import { json, showAdvanced } from '../core/prefs';
import { openArchived } from './chat-list';
import { openWhatsNew } from './footer';
import { bindingFor, display } from '../core/shortcuts';
import { translate } from '../core/i18n';
import { reported } from '../core/call';
import { UNDO_MS } from '../core/undo';
import { newProject } from '../pages/projects';
import { openProject } from '../core/project-page';
import { newAgent } from '../pages/agents';
import { columnWidth, toggleColumnWidth } from '../chat/column-width';
import { privateKnown, privateNow, setPrivate } from '../chat/composer/private-badge';
import { setTheme, storedTheme } from '../theme/theme';
import { isDark } from '../theme/stored-theme';
import { type PaletteInput, type PaletteItem, paletteSections, pushRecent, SECTION_LABEL, withAction } from './palette-model';
import { addTaskItem, paletteItems } from './palette-items';
import { OWN_LIST } from '../core/tasks';
import type { TaskRef } from '../core/generated/ipc';
import { type PaletteEffects, runPalette } from './palette-run';

/** What was chosen last from the palette, on this device: an empty query offers it first. */
const recentPref = json<string[]>('cortex.palette.recent', () => []);

/** Where "New task" adds: the project on screen (its page, or the chat open in it), else the person's own list. */
function taskTarget(): PaletteInput['taskTarget'] {
  const view = state.view;
  const id = view.kind === 'project' ? view.id : view.kind === 'chat' ? (state.conversations.find((c) => c.id === view.id)?.projectId ?? null) : null;
  const project = id ? state.projects.find((p) => p.id === id) : undefined;
  return project ? { projectId: project.id, name: project.name } : { projectId: OWN_LIST, name: null };
}

/** The open tasks of every list, read from the backend (the window keeps no copy of them). */
async function openTodos(): Promise<TaskRef[]> {
  const overview = await api.tasksOverview();
  const lists = await Promise.all(overview.lists.filter((l) => l.open > 0).map((l) => api.projectTasks(l.projectId).then((list) => ({ projectId: l.projectId, list }))));
  return lists.flatMap(({ projectId, list }) => list.tasks.filter((t) => t.status === 'open').map((task) => ({ projectId, task })));
}

/** Puts the focus in the new-task field of the list just opened, once the page has drawn it. */
function focusNewTask(tries = 60) {
  const field = [...document.querySelectorAll<HTMLInputElement>('.ptask-add-input')].find((el) => el.offsetParent !== null);
  if (field) return field.focus();
  if (tries > 0) requestAnimationFrame(() => focusNewTask(tries - 1));
}

/** The window's state as the palette's sources read it. */
function paletteInput(todos: readonly TaskRef[] = []): PaletteInput {
  return {
    todos,
    taskTarget: taskTarget(),
    conversations: state.conversations,
    projects: state.projects,
    agents: state.agents,
    tasks: state.scheduledTasks,
    pillars: palettePillars(navConditions(), state.pillar),
    advanced: showAdvanced.get(),
    privateOn: privateKnown(),
    fullWidth: columnWidth() === 'full',
    dark: isDark(storedTheme()),
    settings: SETTINGS.flatMap((s) => (s.section ? [{ id: s.id, section: s.section, label: s.label, keywords: s.keywords, sectionLabel: sectionDef(s.section).label }] : [])),
  };
}

/** What the palette does to the window. */
const effects: PaletteEffects = {
  navigate: (view) => navigate(view),
  openProject: (id) => openProject(id),
  openPillar,
  openLibrary: (tab) => openLibrary(tab),
  openConnections: (group) => openConnections(group),
  openSettings: (section, setting) => void openSettings(section, setting),
  openChatAt: (id, index) => openChatAt(id, index),
  newChat,
  newProject: () => void newProject(),
  newAgent: () => void newAgent(),
  searchAll: openSearchMode,
  archived: openArchived,
  whatsNew: openWhatsNew,
  toggleAdvanced: () => {
    showAdvanced.set(!showAdvanced.get());
    changed();
  },
  toggleSidebar: () => {
    state.sidebarCollapsed = !state.sidebarCollapsed;
    changed();
  },
  toggleWidth: () => void toggleColumnWidth(),
  runTask: (id) => reported(api.runTask(id)),
  openTasks: (projectId, focusAdd) => {
    if (projectId === OWN_LIST) navigate({ kind: 'page', page: 'projects' });
    else openProject(projectId, 'tasks');
    if (focusAdd) requestAnimationFrame(() => focusNewTask());
  },
  addTask: async (projectId, title) => {
    const list = await reported(api.addTask(projectId, title));
    // The lists keep tasks in the order they were added: the last with this title is the new one.
    return [...list.tasks].reverse().find((t) => t.title === title)?.id ?? null;
  },
  removeTask: (projectId, id) => reported(api.removeTask(projectId, id)).then(() => undefined),
  privateOn: privateNow,
  setPrivate: (on) => reported(setPrivate(on)),
  theme: storedTheme,
  setTheme,
  toast: (message) => toast(message),
  undoToast: (message, undo) => undoToast(message, undo, UNDO_MS),
};

let rowIds = 0;

/** One row: icon, title (the person's text kept as written), its second line, verb and shortcut. */
function rowOf(item: PaletteItem, choose: (alt: boolean) => void): HTMLElement {
  const title = h('span', { class: `palette-title${item.own ? ' no-translate' : ''}` }, item.title);
  const detail = item.detail ? h('small', { class: `palette-detail${item.detailOwn ? ' no-translate' : ''}` }, item.detail) : null;
  const row = h(
    'div',
    { class: 'menu-item palette-row', role: 'option', id: `palette-row-${++rowIds}`, 'aria-selected': 'false' },
    icon(item.icon, 16),
    h('span', { class: 'palette-text' }, title, detail),
    item.verb ? h('span', { class: 'palette-verb' }, item.verb) : null,
    item.shortcut && bindingFor(item.shortcut) ? h('kbd', {}, display(bindingFor(item.shortcut))) : null
  );
  // The focus stays in the field; a click runs the row as Enter would.
  row.addEventListener('mousedown', (e) => e.preventDefault());
  row.addEventListener('click', (e) => choose(e.ctrlKey || e.metaKey));
  return row;
}

/** A hit in what was said, from the local index; a confidential chat's text is never shown (R5.10). */
function hitRow(hit: { id: string; title: string; snippet: string }, choose: () => void): HTMLElement {
  const confidential = state.conversations.find((c) => c.id === hit.id)?.confidential;
  const row = h(
    'div',
    { class: 'menu-item palette-row', role: 'option', id: `palette-row-${++rowIds}`, 'aria-selected': 'false' },
    icon('chat', 16),
    h('span', { class: 'palette-text' }, h('span', { class: 'palette-title no-translate' }, hit.title), hit.snippet && !confidential ? h('small', { class: 'palette-detail no-translate' }, hit.snippet) : null)
  );
  row.addEventListener('mousedown', (e) => e.preventDefault());
  row.addEventListener('click', choose);
  return row;
}

/** The keys the footer teaches; the second action's when the selected row has one. */
function footerOf(item: PaletteItem | null): HTMLElement {
  const key = (k: string, what: string) => h('span', {}, h('kbd', {}, k), ' ', what);
  return h('div', { class: 'palette-foot', 'aria-hidden': 'true' }, key('↑↓', 'Move'), key('Enter', item?.verb ?? 'Open'), item?.alt ? key(display('Mod+Enter'), item.alt.label) : null, key('Esc', 'Close'));
}

export function openSearch() {
  let items = paletteItems(paletteInput());
  void modal((close) => {
    const input = h('input', {
      class: 'input palette-input',
      placeholder: 'Search chats, projects, agents and actions, or #tag',
      role: 'combobox',
      'aria-label': 'Command palette',
      'aria-expanded': 'true',
      'aria-controls': 'palette-list',
      'aria-autocomplete': 'list',
    });
    const results = h('div', { class: 'search-results palette-results', id: 'palette-list', role: 'listbox', 'aria-label': 'Results' });
    const foot = h('div', {});
    let rows: { el: HTMLElement; item: PaletteItem | null; run: (alt: boolean) => void }[] = [];
    let active = 0;

    const choose = (item: PaletteItem, alt: boolean) => {
      const action = alt && item.alt ? item.alt.run : item.run;
      close();
      recentPref.set(pushRecent(recentPref.get(), item.id));
      void runPalette(action, effects).catch(() => undefined);
    };
    const select = (index: number) => {
      if (!rows.length) return void input.removeAttribute('aria-activedescendant');
      active = (index + rows.length) % rows.length;
      rows.forEach((r, i) => {
        r.el.classList.toggle('active', i === active);
        r.el.setAttribute('aria-selected', String(i === active));
      });
      const row = rows[active]!;
      input.setAttribute('aria-activedescendant', row.el.id);
      row.el.scrollIntoView({ block: 'nearest' });
      clear(foot, footerOf(row.item));
    };

    let latest = 0;
    const render = async () => {
      const query = input.value;
      const sections = withAction(paletteSections(items, query, recentPref.get(), translate), addTaskItem(query, taskTarget()));
      rows = [];
      const groups = sections.map((s) => {
        const heading = h('div', { class: 'menu-heading', id: `palette-group-${++rowIds}` }, SECTION_LABEL[s.section]);
        const list = s.items.map((item) => {
          const el = rowOf(item, (alt) => choose(item, alt));
          rows.push({ el, item, run: (alt) => choose(item, alt) });
          return el;
        });
        return h('div', { role: 'group', 'aria-labelledby': heading.id }, heading, ...list);
      });
      clear(results, groups.length ? groups : h('p', { class: 'muted palette-empty' }, 'Nothing found.'));
      select(0);
      const q = query.trim().toLowerCase();
      if (q.length < 2 || q.startsWith('#')) return;
      // What was said in chats, from the local index (no network); chats already listed are left out.
      const ticket = ++latest;
      const hits = await api.search(q).catch(() => []);
      if (ticket !== latest) return;
      const listed = new Set(rows.map((r) => r.item?.run).flatMap((a) => (a?.kind === 'chat' ? [a.id] : [])));
      const extra = hits.filter((hit) => !listed.has(hit.id)).slice(0, 8);
      if (!extra.length) return;
      results.querySelector('.palette-empty')?.remove();
      const heading = h('div', { class: 'menu-heading', id: `palette-group-${++rowIds}` }, 'In your messages');
      const list = extra.map((hit) => {
        const go = () => {
          close();
          navigate({ kind: 'chat', id: hit.id });
        };
        const el = hitRow(hit, go);
        rows.push({ el, item: null, run: go });
        return el;
      });
      results.append(h('div', { role: 'group', 'aria-labelledby': heading.id }, heading, ...list));
      if (rows.length === extra.length) select(0);
    };
    input.addEventListener('input', () => void render());
    // Tasks are found by title once their lists are read; a query typed meanwhile is ranked again.
    void openTodos().then(
      (todos) => {
        items = paletteItems(paletteInput(todos));
        if (input.value.trim() && input.isConnected) void render();
      },
      () => undefined // The palette still finds everything else.
    );
    input.addEventListener('keydown', (e) => {
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        e.preventDefault();
        select(active + (e.key === 'ArrowDown' ? 1 : -1));
      } else if (e.key === 'Enter' && !e.isComposing) {
        // Else the same key reaches the button focused again on closing.
        e.preventDefault();
        rows[active]?.run(e.ctrlKey || e.metaKey);
      } else if (e.key === 'Escape' && input.value) {
        // As Raycast and the settings search: the first Esc clears, the next one closes.
        e.preventDefault();
        e.stopPropagation();
        input.value = '';
        void render();
      }
    });
    void render();
    return h('div', { class: 'dialog-small wide palette' }, h('h2', { class: 'sr-only' }, 'Command palette'), input, results, foot);
  });
}
