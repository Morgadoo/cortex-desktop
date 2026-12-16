/**
 * The Library (Biblioteca, roadmap R2.10, report 04 L3): the one page for knowledge outside a
 * project. Which sections it has, which tabs show in simple and advanced mode, what its search
 * finds, and the one function every other module calls to open it. No DOM here, so the rules are
 * unit-tested; `pages/library.ts` draws what this module says.
 */
import { navigate, type View } from './state';

/** The Library's sections: the kinds of knowledge, the Artefactos slot, and Sources. */
export type LibrarySection = 'memories' | 'pages' | 'files' | 'instructions' | 'skills' | 'workflows' | 'resources' | 'apps' | 'sources';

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
}

/** Every section, in tab order. */
export const LIBRARY_SECTIONS: readonly SectionDef[] = [
  {
    id: 'memories',
    label: 'Memories',
    icon: 'sparkle',
    description: 'Short facts the assistant always keeps in mind.',
    level: 'basic',
    empty: { title: 'No memories yet', body: 'The assistant saves lasting facts as you chat, like your role and how you like answers. You can also add one yourself.', action: 'Add a memory' },
  },
  {
    id: 'pages',
    label: 'Pages',
    icon: 'book',
    description: 'Longer notes the assistant recalls when they are relevant.',
    level: 'basic',
    empty: { title: 'No pages yet', body: 'Pages hold longer context: a client, a trip, how you like reports. Ask “keep this as a knowledge page” in a chat, or write one.', action: 'New page' },
  },
  {
    id: 'files',
    label: 'File libraries',
    icon: 'library',
    description: 'Collections of documents the assistant searches and cites.',
    level: 'basic',
    empty: { title: 'No file libraries yet', body: 'Create a library and add documents or a folder; the assistant searches them when it answers.', action: 'New library' },
  },
  {
    id: 'instructions',
    label: 'Instructions',
    icon: 'edit',
    description: 'How the assistant should address you and answer.',
    level: 'basic',
    empty: { title: 'No instructions yet', body: 'Tell the assistant your name, the tone you prefer and anything it should always do.', action: 'Edit instructions' },
  },
  {
    id: 'skills',
    label: 'Skills',
    icon: 'skill',
    description: 'Know-how the assistant uses for a kind of task.',
    level: 'content',
    empty: { title: 'No skills yet', body: 'A skill teaches the assistant how to do one kind of task. Write one, import one, or show it by recording a task.', action: 'New skill' },
  },
  {
    id: 'workflows',
    label: 'Workflows',
    icon: 'workflow',
    description: 'Step-by-step recipes for work you repeat.',
    level: 'content',
    empty: { title: 'No workflows yet', body: 'Describe work you repeat and the assistant turns it into steps you run from the + menu.', action: 'New workflow' },
  },
  // The Artefactos slot (ARTIFACT_SECTIONS): R2.12 replaces these two with one gallery.
  {
    id: 'resources',
    label: 'Resources',
    icon: 'files',
    description: 'Files, documents and images your chats made.',
    level: 'content',
    empty: { title: 'Nothing made yet', body: 'What the assistant makes in a chat, a document, an image, a file, is kept here. Ask for one in any chat.', action: null },
  },
  {
    id: 'apps',
    label: 'Apps',
    icon: 'apps',
    description: 'Small apps the assistant built for you.',
    level: 'content',
    empty: { title: 'No apps yet', body: 'Ask for one in any chat: “build me a pomodoro timer”.', action: null },
  },
  {
    id: 'sources',
    label: 'Sources',
    icon: 'globe',
    description: 'Where your knowledge comes from, with how far to trust it.',
    level: 'reserved',
    empty: { title: 'Coming soon', body: 'Sources will list the pages and documents your knowledge comes from.', action: null },
  },
];

/** The Artefactos slot: the sections the Artefactos gallery (R2.12) replaces, drawn together. */
export const ARTIFACT_SECTIONS: readonly LibrarySection[] = ['resources', 'apps'];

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

/** The view key of the Library at a tab: each tab is built afresh, and back and forward walk tabs. */
export function libraryKey(tab: LibraryTab = 'all'): string {
  return ['page', 'library', tab].join(':');
}

/** The Library's view, at a tab (All when none). */
export function libraryView(tab: LibraryTab = 'all'): View {
  return { kind: 'page', page: 'library', tab };
}

/** Opens the Library: the one way into knowledge outside a project. */
export function openLibrary(tab: LibraryTab = 'all') {
  navigate(libraryView(tab));
}
