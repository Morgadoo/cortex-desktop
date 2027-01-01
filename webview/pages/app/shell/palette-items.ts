/**
 * What the command palette can find, built from the window's state (`PaletteInput`): actions,
 * chats, projects, agents with their scheduled tasks ("Run now"), pages and every setting. No DOM
 * and no calls, so the sources are unit-tested; `palette-model.ts` ranks them.
 */
import type { Pillar } from '../core/pillars';
import type { PaletteCommand, PaletteInput, PaletteItem } from './palette-model';

/** How the palette names each pillar; its shortcut is named after it. */
const PILLAR_ITEM: Record<Pillar, { title: string; icon: string }> = {
  chat: { title: 'Chat', icon: 'chat' },
  projects: { title: 'Projects', icon: 'folder' },
  code: { title: 'Code', icon: 'code' },
  agents: { title: 'Agents', icon: 'user' },
};

const command = (id: PaletteCommand, title: string, icon: string, extra: Partial<PaletteItem> = {}): PaletteItem => ({
  id: `cmd:${id}`,
  section: 'actions',
  title,
  own: false,
  icon,
  keywords: [],
  run: { kind: 'command', command: id },
  ...extra,
});

/** Where a task goes, as a row's second line: the project's name, or the person's own list. */
const listDetail = (name: string | null): Pick<PaletteItem, 'detail' | 'detailOwn'> => (name === null ? { detail: 'Your tasks', detailOwn: false } : { detail: name, detailOwn: true });

/** "New task": opens the list it would go to, its field ready; in the project on screen, else the person's own. */
function newTaskItem(input: PaletteInput): PaletteItem {
  const { projectId, name } = input.taskTarget;
  return { id: 'cmd:newTask', section: 'actions', title: 'New task', own: false, icon: 'checklist', keywords: ['todo', 'reminder', 'Tasks'], run: { kind: 'openTasks', projectId, focusAdd: true }, suggested: true, ...listDetail(name) };
}

/**
 * With words typed, a last action adds them as a task where "New task" would, so a thought becomes
 * a task without leaving the keyboard. Not for `#tag` searches nor a single letter.
 */
export function addTaskItem(query: string, target: PaletteInput['taskTarget']): PaletteItem | null {
  const title = query.trim();
  if (title.length < 2 || title.startsWith('#')) return null;
  return {
    id: 'cmd:addTask',
    section: 'actions',
    title,
    own: true,
    icon: 'plus',
    keywords: [],
    verb: 'Add as a task',
    run: { kind: 'addTask', projectId: target.projectId, listName: target.name, title },
    ...listDetail(target.name),
  };
}

/** The actions: making things, the switches (Privado, width, theme) and a few tools. */
export function actionItems(input: PaletteInput): PaletteItem[] {
  const privateTitle = input.privateOn === null ? 'Switch Private on or off' : input.privateOn ? 'Turn Private off' : 'Turn Private on';
  return [
    command('newChat', 'New chat', 'plus', { shortcut: 'newChat', suggested: true }),
    newTaskItem(input),
    command('newProject', 'New project', 'folder', { suggested: true }),
    command('newAgent', 'New agent', 'user', { suggested: true }),
    command('togglePrivate', privateTitle, 'shield', { keywords: ['Private (on this computer)', 'local', 'offline'], suggested: true }),
    command('toggleWidth', input.fullWidth ? 'Normal width' : 'Full width', 'columns', { shortcut: 'columnWidth', keywords: ['column', 'wide'], suggested: true }),
    command(input.dark ? 'themeLight' : 'themeDark', input.dark ? 'Use the light theme' : 'Use the dark theme', input.dark ? 'sun' : 'moon', { keywords: ['Theme', 'appearance'], suggested: true }),
    command(input.dark ? 'themeDark' : 'themeLight', input.dark ? 'Use the dark theme' : 'Use the light theme', input.dark ? 'moon' : 'sun', { keywords: ['Theme', 'appearance'], queryOnly: true, current: true }),
    command('themeSystem', 'Follow the system theme', 'monitor', { keywords: ['Theme', 'appearance'], queryOnly: true }),
    command('searchAll', 'Search everything…', 'search', { shortcut: 'searchAll' }),
    command('toggleAdvanced', input.advanced ? 'Hide advanced options' : 'Show advanced options', 'settings'),
    command('toggleSidebar', 'Toggle sidebar', 'sidebar', { shortcut: 'sidebar' }),
    command('archived', 'Archived chats', 'archive'),
    command('whatsNew', "What's new", 'sparkle'),
  ];
}

const page = (id: string, title: string, icon: string, run: PaletteItem['run'], extra: Partial<PaletteItem> = {}): PaletteItem => ({ id: `page:${id}`, section: 'pages', title, own: false, icon, keywords: [], run, ...extra });

/** The places: the pillars the sidebar shows, the Library's tabs, Ligações, Activity and Scheduled. */
export function pageItems(input: PaletteInput): PaletteItem[] {
  return [
    ...input.pillars.map((p) => page(p, PILLAR_ITEM[p].title, PILLAR_ITEM[p].icon, { kind: 'pillar', pillar: p }, { shortcut: p, suggested: p === 'agents' })),
    page('activity', 'Activity', 'checklist', { kind: 'page', page: 'activity' }, { keywords: ['Needs you', 'runs'], suggested: true }),
    page('scheduled', 'Routines', 'clock', { kind: 'page', page: 'scheduled' }, { keywords: ['scheduled', 'tasks', 'reminders'] }),
    // Offered where Code is: the same condition decides both.
    ...(input.pillars.includes('code') ? [page('packages', 'Code packages', 'outputs', { kind: 'page', page: 'packages' }, { keywords: ['dependencies', 'libraries', 'vulnerabilities', 'security', 'npm', 'pip', 'cargo'] })] : []),
    page('library', 'Library', 'library', { kind: 'library' }),
    page('memories', 'Memories', 'sparkle', { kind: 'library', tab: 'memories' }),
    page('instructions', 'Instructions', 'edit', { kind: 'library', tab: 'instructions' }),
    page('skills', 'Skills', 'skill', { kind: 'library', tab: 'skills' }),
    page('files', 'File libraries', 'library', { kind: 'library', tab: 'files' }),
    page('notes', 'Notes', 'book', { kind: 'library', tab: 'notes' }),
    page('workflows', 'Workflows', 'workflow', { kind: 'library', tab: 'workflows' }),
    page('artifacts', 'Artifacts', 'grid', { kind: 'library', tab: 'artifacts' }),
    page('connections', 'Connections', 'plug', { kind: 'connections' }),
    page('web-search', 'Web search engine', 'globe', { kind: 'connections', group: 'web-search' }),
    page('messengers', 'Messengers (Telegram, Slack, Discord)', 'chat', { kind: 'connections', group: 'messengers' }),
    page('mcp', 'Add MCP server', 'plus', { kind: 'connections', group: 'custom' }),
    page('settings', 'Settings', 'settings', { kind: 'settings', section: 'profile' }, { shortcut: 'settings', suggested: true }),
    page('providers', 'Providers & models', 'key', { kind: 'settings', section: 'model', setting: 'providers-and-api-keys' }),
    page('audio', 'Voice settings', 'mic', { kind: 'settings', section: 'voice', setting: 'speech-to-text' }, { keywords: ['Audio settings'] }),
    page('appearance', 'Appearance', 'palette', { kind: 'settings', section: 'appearance' }),
    page('deleted', 'Recently deleted', 'trash', { kind: 'settings', section: 'privacy', setting: 'recently-deleted' }),
  ];
}

/** The open tasks of every list (R4.9), by title; Enter opens their list. */
export function todoItems(input: PaletteInput): PaletteItem[] {
  const names = new Map(input.projects.map((p) => [p.id, p.name]));
  // A list whose project is gone is not offered: there is no tab to open.
  const shown = input.todos.filter((t) => t.projectId === '' || names.has(t.projectId));
  return shown.map(({ projectId, task }) => ({
    id: `todo:${projectId}:${task.id}`,
    section: 'tasks',
    title: task.title,
    own: true,
    icon: 'checklist',
    keywords: [],
    verb: 'Open',
    run: { kind: 'openTasks', projectId },
    queryOnly: true,
    ...listDetail(projectId ? (names.get(projectId) ?? null) : null),
  }));
}

/** Every chat, archived ones too; the bookmarks of those that are not confidential (R5.10). */
export function chatItems(input: PaletteInput): PaletteItem[] {
  const chats = input.conversations.map(
    (c): PaletteItem => ({
      id: `chat:${c.id}`,
      section: 'chats',
      title: c.title || 'Untitled',
      own: Boolean(c.title),
      icon: c.archived ? 'archive' : c.pinned ? 'pin' : 'chat',
      keywords: [],
      run: { kind: 'chat', id: c.id },
      at: Date.parse(c.updatedAt) || 0,
      pinned: c.pinned && !c.archived,
      tags: c.tags,
      // Archived chats are found, never offered unasked.
      queryOnly: c.archived,
    })
  );
  const marks = input.conversations
    .filter((c) => !c.confidential)
    .flatMap((c) =>
      (c.bookmarks ?? []).map(
        ([index, snippet]): PaletteItem => ({
          id: `mark:${c.id}:${index}`,
          section: 'bookmarks',
          title: c.title || 'Untitled',
          own: Boolean(c.title),
          detail: snippet,
          detailOwn: true,
          icon: 'bookmark',
          keywords: [],
          run: { kind: 'chatAt', id: c.id, index },
          queryOnly: true,
        })
      )
    );
  return [...chats, ...marks];
}

export function projectItems(input: PaletteInput): PaletteItem[] {
  return input.projects.map((p) => ({ id: `project:${p.id}`, section: 'projects', title: p.name, own: true, icon: 'folder', keywords: [], run: { kind: 'openProject', id: p.id }, queryOnly: true }));
}

/**
 * Each agent (Enter opens its page, Mod+Enter starts a chat with it), and each scheduled task,
 * which Enter runs now (U2-11: "Correr Resumo da manhã" without the mouse).
 */
export function agentItems(input: PaletteInput): PaletteItem[] {
  const agents = input.agents.map(
    (a): PaletteItem => ({
      id: `agent:${a.id}`,
      section: 'agents',
      title: a.name,
      own: true,
      detail: a.title || undefined,
      detailOwn: true,
      icon: 'user',
      keywords: [],
      run: { kind: 'agent', id: a.id },
      alt: { label: 'New chat with this agent', run: { kind: 'agentChat', id: a.id } },
      queryOnly: true,
    })
  );
  const tasks = input.tasks.map((t): PaletteItem => {
    const agent = input.agents.find((a) => a.id === t.agentId);
    return {
      id: `task:${t.id}`,
      section: 'agents',
      title: t.title,
      own: true,
      detail: agent?.name,
      detailOwn: true,
      verb: 'Run now',
      icon: 'play',
      keywords: ['run'],
      run: { kind: 'runTask', id: t.id, title: t.title },
      alt: { label: 'Open in Scheduled', run: { kind: 'page', page: 'scheduled' } },
      queryOnly: true,
    };
  });
  return [...agents, ...tasks];
}

/** Every setting, opened at its row; advanced ones too (the dialog shows them for that visit). */
export function settingItems(input: PaletteInput): PaletteItem[] {
  return input.settings.map((s) => ({
    id: `setting:${s.id}`,
    section: 'settings',
    title: s.label,
    own: false,
    detail: s.sectionLabel,
    icon: 'settings',
    keywords: s.keywords.split(' '),
    run: { kind: 'settings', section: s.section, setting: s.id },
    queryOnly: true,
  }));
}

/** Everything the palette can find. */
export function paletteItems(input: PaletteInput): PaletteItem[] {
  return [...actionItems(input), ...chatItems(input), ...projectItems(input), ...todoItems(input), ...agentItems(input), ...pageItems(input), ...settingItems(input)];
}
