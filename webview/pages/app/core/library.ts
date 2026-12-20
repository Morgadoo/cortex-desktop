/**
 * The Library (Biblioteca, roadmap R2.10, report 04 L3): the one page for knowledge outside a
 * project, and the Artefactos gallery (R2.12). Which sections it has, which tabs show in simple and advanced mode, what its search
 * finds, and the one function every other module calls to open it. No DOM here, so the rules are
 * unit-tested; `pages/library.ts` draws what this module says.
 */
import { textPref } from './prefs';
import { projectScope } from './project-page';
import { navigate, state, type View } from './state';

/** The Library's sections: the kinds of knowledge, the Artefactos gallery, and Sources. */
export type LibrarySection = 'memories' | 'pages' | 'files' | 'notes' | 'instructions' | 'skills' | 'workflows' | 'artifacts' | 'sources';

/** A tab of the Library: All (one card per section) or a section. */
export type LibraryTab = 'all' | LibrarySection;

/**
 * When a section shows. `basic`: always. `content`: in simple mode only once the user has one
 * (report 04 §3.2), always in advanced mode. `reserved`: advanced mode only, disabled (no content yet).
 */
export type SectionLevel = 'basic' | 'content' | 'reserved';

export interface SectionDef {
  id: LibrarySection;
  label: string;
  icon: string;
  /** What the section holds, in one line. */
  description: string;
  level: SectionLevel;
  /** What an empty section says: its title, how to add one, and the button that adds one (if the app can). */
  empty: { title: string; body: string; action: string | null };
  /** What the section says in a project scope when it cannot belong to a project (R4.8); `null` when it can. */
  unscoped: string | null;
  /** Its group, in tab order: what the assistant knows about you, your files, what it can do, what it made. */
  group: LibraryGroup;
}

/** The Library's groups (package naming-and-ia): a thin separator starts each one after the first. */
export type LibraryGroup = 'you' | 'files' | 'abilities' | 'made';

/** Every section, in tab order: memories first (UX audit), then by group. */
export const LIBRARY_SECTIONS: readonly SectionDef[] = [
  {
    id: 'memories',
    label: 'Memories',
    icon: 'sparkle',
    description: 'Facts the assistant can recall as you chat.',
    level: 'basic',
    empty: { title: 'No memories yet', body: 'The assistant saves lasting facts as you chat, like your role and how you like answers. You can also add one yourself.', action: 'Add a memory' },
    unscoped: null,
    group: 'you',
  },
  {
    id: 'instructions',
    label: 'Instructions',
    icon: 'edit',
    description: 'How the assistant should address you and answer.',
    level: 'basic',
    empty: { title: 'No instructions yet', body: 'Tell the assistant your name, the tone you prefer and anything it should always do.', action: 'Edit instructions' },
    unscoped: null,
    group: 'you',
  },
  {
    id: 'pages',
    label: 'Pages',
    icon: 'book',
    description: 'Longer notes the assistant recalls when they are relevant.',
    level: 'basic',
    empty: { title: 'No pages yet', body: 'Pages hold longer context: a client, a trip, how you like reports. Ask “keep this as a knowledge page” in a chat, or write one.', action: 'New page' },
    unscoped: 'Pages are not kept per project: every chat can use them.',
    group: 'you',
  },
  {
    id: 'files',
    label: 'File libraries',
    icon: 'library',
    description: 'Collections of documents the assistant searches and cites.',
    level: 'basic',
    empty: { title: 'No file libraries yet', body: 'Create a library and add documents or a folder; the assistant searches them when it answers.', action: 'New library' },
    unscoped: null,
    group: 'files',
  },
  {
    id: 'notes',
    label: 'Notes',
    icon: 'book',
    description: 'Read and edit local Markdown notes without importing them.',
    level: 'basic',
    empty: { title: 'Notes', body: 'Read and edit local Markdown notes without importing them.', action: 'Open Obsidian folder' },
    unscoped: 'Notes are not kept per project.',
    group: 'files',
  },
  {
    id: 'skills',
    label: 'Skills',
    icon: 'skill',
    description: 'Know-how the assistant uses for a kind of task.',
    level: 'content',
    empty: { title: 'No skills yet', body: 'A skill teaches the assistant how to do one kind of task. Write one, import one, or show it by recording a task.', action: 'New skill' },
    unscoped: 'Skills are not kept per project: every chat can use them.',
    group: 'abilities',
  },
  {
    id: 'workflows',
    label: 'Workflows',
    icon: 'workflow',
    description: 'Step-by-step recipes for work you repeat.',
    level: 'content',
    empty: { title: 'No workflows yet', body: 'Describe work you repeat and the assistant turns it into steps you run from the + menu.', action: 'New workflow' },
    unscoped: 'Workflows are not kept per project: you can run them in any chat.',
    group: 'abilities',
  },
  // The Artefactos gallery (R2.12, report 09 §9.2), which replaced Resources and Apps.
  {
    id: 'artifacts',
    label: 'Artifacts',
    icon: 'grid',
    description: 'Documents, presentations, sheets, apps and images made in your chats.',
    level: 'basic',
    empty: { title: 'No artifacts yet', body: 'You have no artifacts yet. Ask for a document, a sheet or an app in a chat and it shows here.', action: null },
    unscoped: null,
    group: 'made',
  },
  {
    id: 'sources',
    label: 'Sources',
    icon: 'globe',
    description: 'Where your knowledge comes from, with how far to trust it.',
    level: 'reserved',
    empty: { title: 'Coming soon', body: 'Sources will list the pages and documents your knowledge comes from.', action: null },
    unscoped: null,
    group: 'made',
  },
];

/** The Artefactos gallery's section, drawn after the kinds of knowledge, past a separator. */
export const ARTIFACT_SECTION: LibrarySection = 'artifacts';

export function sectionDef(id: LibrarySection): SectionDef {
  // Every LibrarySection is in LIBRARY_SECTIONS (tested).
  return LIBRARY_SECTIONS.find((s) => s.id === id) as SectionDef;
}

/** Whether a section is reserved: drawn disabled, never opened, never searched. */
export function isReserved(id: LibrarySection): boolean {
  return sectionDef(id).level === 'reserved';
}

export type LibraryCounts = Partial<Record<LibrarySection, number>>;

/**
 * The tabs to draw: All, then each section by its level. The tab in use always shows, so a link
 * to a section hidden in simple mode still lands on it.
 */
export function visibleTabs(c: { advanced: boolean; counts: LibraryCounts; current: LibraryTab }): LibraryTab[] {
  const shown = LIBRARY_SECTIONS.filter((s) => {
    if (s.id === c.current) return true;
    if (s.level === 'basic') return true;
    if (s.level === 'reserved') return c.advanced;
    return c.advanced || (c.counts[s.id] ?? 0) > 0;
  }).map((s) => s.id);
  return ['all', ...shown];
}

/** One thing in the Library, as its search sees it. */
export interface LibraryItem {
  section: LibrarySection;
  id: string;
  title: string;
  /** Other text it is found by: a fact's text, a page's body, a library's documents. */
  detail: string;
  /** The project it belongs to, when it belongs to one (R4.8). */
  project?: string | null;
}

/** Lower case without accents, so "Ação" is found by "acao". */
function fold(text: string): string {
  return text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
}

/**
 * The items whose title or detail holds every word of the query, in tab order; within a section,
 * those whose title matches come first. An empty query finds nothing; reserved sections are never
 * searched.
 */
export function searchLibrary(items: readonly LibraryItem[], query: string): LibraryItem[] {
  const words = fold(query).split(/\s+/).filter(Boolean);
  if (!words.length) return [];
  const order = (s: LibrarySection) => LIBRARY_SECTIONS.findIndex((d) => d.id === s);
  return items
    .filter((i) => !isReserved(i.section))
    .map((i) => ({ i, title: fold(i.title), all: `${fold(i.title)} ${fold(i.detail)}` }))
    .filter((x) => words.every((w) => x.all.includes(w)))
    .sort((a, b) => order(a.i.section) - order(b.i.section) || Number(words.every((w) => b.title.includes(w))) - Number(words.every((w) => a.title.includes(w))))
    .map((x) => x.i);
}

/** Items grouped by section, in tab order, empty sections left out. */
export function groupBySection(items: readonly LibraryItem[]): [LibrarySection, LibraryItem[]][] {
  return LIBRARY_SECTIONS.map((s): [LibrarySection, LibraryItem[]] => [s.id, items.filter((i) => i.section === s.id)]).filter(([, list]) => list.length > 0);
}

/** How many items each section holds. */
export function countsOf(items: readonly LibraryItem[]): LibraryCounts {
  const counts: LibraryCounts = {};
  for (const i of items) counts[i.section] = (counts[i.section] ?? 0) + 1;
  return counts;
}

// The scope (R4.8, report 04 L3): everything, or one project's knowledge.

/** What the Library shows: `all`, or the id of one project. */
export type LibraryScope = 'all' | (string & {});

/** The sections whose items can belong to a project; the others say so in a project scope. */
export const PROJECT_SCOPED: readonly LibrarySection[] = ['memories', 'files', 'instructions', 'artifacts'];

export function hasProjectScope(section: LibrarySection): boolean {
  return PROJECT_SCOPED.includes(section);
}

/** The items a scope shows: every item for `all`; for a project, its items of the sections that have a project scope. */
export function scopeItems(items: readonly LibraryItem[], scope: LibraryScope): LibraryItem[] {
  if (scope === 'all') return [...items];
  return items.filter((i) => hasProjectScope(i.section) && i.project === scope);
}

/** The project a fact applies in, read from its scope (`project:<id>`), or `null` for a fact that applies everywhere. */
export function memoryProject(scope: string | null | undefined): string | null {
  const prefix = projectScope('');
  return scope?.startsWith(prefix) && scope.length > prefix.length ? scope.slice(prefix.length) : null;
}

/** The project an artifact belongs to: the one it names, else the project of the chat it was made in. */
export function artifactProject(item: { projectId?: string | null; chatId?: string | null }, chats: readonly { id: string; projectId?: string | null }[]): string | null {
  if (item.projectId) return item.projectId;
  return chats.find((c) => c.id === item.chatId)?.projectId ?? null;
}

/** The scope the user last chose, on this device. Only an explicit choice writes it. */
export const libraryScope = textPref('cortex.libraryScope');

/** The remembered scope: the stored project while it exists, else everything. */
export function rememberedScope(projects: readonly { id: string }[]): LibraryScope {
  const id = libraryScope.get();
  return id && id !== 'all' && projects.some((p) => p.id === id) ? id : 'all';
}

/** The view key of the Library at a tab and scope: each is built afresh, and back and forward walk them. */
export function libraryKey(tab: LibraryTab = 'all', scope: LibraryScope = 'all'): string {
  return ['page', 'library', tab, ...(scope === 'all' ? [] : [scope])].join(':');
}

/** The Library's view, at a tab (All when none) and scope; `all` leaves the scope out. */
export function libraryView(tab: LibraryTab = 'all', scope: LibraryScope = 'all'): View {
  return scope === 'all' ? { kind: 'page', page: 'library', tab } : { kind: 'page', page: 'library', tab, scope };
}

/**
 * Opens the Library: the one way into knowledge outside a project. With a scope, that scope is
 * the user's choice and is remembered; without one, the Library opens at the remembered scope.
 */
export function openLibrary(tab: LibraryTab = 'all', scope?: LibraryScope) {
  if (scope !== undefined) libraryScope.set(scope);
  navigate(libraryView(tab, scope ?? rememberedScope(state.projects)));
}

/**
 * Whether the tab at `i` of `tabs` starts a group, after the first group, so a thin separator goes
 * before it. "All" belongs to no group.
 */
export function startsGroup(tabs: readonly LibraryTab[], i: number): boolean {
  const t = tabs[i];
  if (!t || t === 'all') return false;
  const before = tabs.slice(0, i).filter((x): x is LibrarySection => x !== 'all');
  const previous = before[before.length - 1];
  return previous !== undefined && sectionDef(previous).group !== sectionDef(t).group;
}
