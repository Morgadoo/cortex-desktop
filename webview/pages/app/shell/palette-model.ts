/**
 * The command palette's model (Ctrl+K, UX audit U2-11), without the window: what it can find
 * (chats, projects, agents and their tasks, pages, settings, actions), how a query ranks it, which
 * sections show, and what an empty query offers. Ranking follows Raycast's root search: exact and
 * prefix matches first, then what the person chose recently, then looser and fuzzy matches. Every
 * item is built from what the window already holds, so searching costs no call and no network.
 * A confidential chat (R5.10) shows its title on its own row, as the sidebar does, and lends it to
 * nothing else: no snippet, no bookmark text.
 */
import type { ConnectionGroup } from '../core/connections';
import type { Agent, ConversationSummary, Project, Task, TaskRef } from '../core/generated/ipc';
import type { LibraryTab } from '../core/library';
import type { Pillar } from '../core/pillars';
import type { SettingsSection } from '../core/generated/ipc';
import type { SettingId } from '../core/generated/settings';
import type { ShortcutAction } from '../core/shortcuts';
import type { Page } from '../core/state';

/** The palette's own commands: what an action item does that is not opening a place. */
export type PaletteCommand = 'newChat' | 'newProject' | 'newAgent' | 'togglePrivate' | 'toggleWidth' | 'themeLight' | 'themeDark' | 'themeSystem' | 'toggleAdvanced' | 'toggleSidebar' | 'searchAll' | 'archived' | 'whatsNew';

/** What choosing an item does; `palette-run.ts` carries it out. */
export type PaletteAction =
  | { kind: 'command'; command: PaletteCommand }
  | { kind: 'chat'; id: string }
  | { kind: 'chatAt'; id: string; index: number }
  | { kind: 'openProject'; id: string }
  | { kind: 'agent'; id: string }
  | { kind: 'agentChat'; id: string }
  | { kind: 'runTask'; id: string; title: string }
  /** A task list (R4.9): a project's Tasks tab, or the person's own list ('') on Projects. */
  | { kind: 'openTasks'; projectId: string; focusAdd?: boolean }
  /** Adds the query as a task to a list, with Undo. */
  | { kind: 'addTask'; projectId: string; listName: string | null; title: string }
  | { kind: 'pillar'; pillar: Pillar }
  | { kind: 'page'; page: Extract<Page, 'activity' | 'scheduled'> }
  | { kind: 'library'; tab?: LibraryTab }
  | { kind: 'connections'; group?: ConnectionGroup }
  | { kind: 'settings'; section: SettingsSection; setting?: SettingId };

/** The palette's sections; "Recent" and "Pinned" show only with an empty query. */
export type PaletteSection = 'recent' | 'pinned' | 'actions' | 'chats' | 'projects' | 'tasks' | 'agents' | 'pages' | 'settings' | 'bookmarks';

/** Each section's heading. */
export const SECTION_LABEL: Record<PaletteSection, string> = {
  recent: 'Recent',
  pinned: 'Pinned',
  actions: 'Actions',
  chats: 'Chats',
  projects: 'Projects',
  tasks: 'Tasks',
  agents: 'Agents',
  pages: 'Pages',
  settings: 'Settings',
  bookmarks: 'Bookmarks',
};

export interface PaletteItem {
  /** Stable across openings ("chat:<id>", "cmd:newChat"): what the recent list keeps. */
  id: string;
  section: PaletteSection;
  title: string;
  /** The title is the person's text (a chat's or agent's name): matched and shown as written. */
  own: boolean;
  /** A second line: the app's text, or the person's when `detailOwn`. */
  detail?: string;
  detailOwn?: boolean;
  /** The verb shown on the row ("Run now"), the app's text. */
  verb?: string;
  icon: string;
  /** The shortcut that does the same (shown with its current binding). */
  shortcut?: ShortcutAction;
  /** More words that find it (the app's text, also matched translated). */
  keywords: string[];
  run: PaletteAction;
  /** Mod+Enter's action, with its name for the hint. */
  alt?: { label: string; run: PaletteAction };
  /** When it last changed (chats), for the order among equals. */
  at?: number;
  /** Offered with an empty query, in the "Actions" section. */
  suggested?: boolean;
  /** What it would switch to is already so (the theme in use): never offered unasked. */
  current?: boolean;
  /** Matched only by a query (the many settings never fill an empty palette). */
  queryOnly?: boolean;
  /** A pinned chat: an empty query lists it under "Pinned". */
  pinned?: boolean;
  /** A chat's tags, for `#tag`. */
  tags?: string[];
}

/** The translation of a piece of interface text, or null (`core/i18n.ts → translate`). */
export type Translate = (text: string) => string | null;

/** Lower case without accents, so "acoes" finds "Ações". */
export function fold(text: string): string {
  return text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
}

const words = (text: string) => text.split(/[^\p{L}\p{N}#]+/u).filter(Boolean);

/** How well an item matches, from strongest to none. */
export enum Match {
  None = 0,
  Fuzzy = 1,
  Contains = 2,
  WordsPrefix = 3,
  WordPrefix = 4,
  Prefix = 5,
  Exact = 6,
}

/** The strong matches that rank before what was chosen recently. */
export const STRONG = Match.WordPrefix;

/** Whether `q`'s letters appear in `text` in order (VS Code's quick open). */
function fuzzy(q: string, text: string): boolean {
  let at = 0;
  for (const c of q.replace(/\s+/g, '')) {
    at = text.indexOf(c, at) + 1;
    if (at === 0) return false;
  }
  return true;
}

/** How an item matches `query` (already folded), in English or in the interface language. */
export function matchItem(item: PaletteItem, query: string, tr: Translate): Match {
  if (!query) return Match.Contains;
  const side = (texts: (string | undefined)[], own: boolean) => texts.flatMap((t) => (t ? [fold(t), ...(own ? [] : [fold(tr(t) ?? '')])] : [])).filter(Boolean);
  // A verb reads as the start of the title ("Run now Morning summary"), as Raycast's actions do.
  const verbs = item.verb ? side([item.verb], false).map((v) => `${v} ${fold(item.title)}`) : [];
  const titles = [...side([item.title], item.own), ...verbs];
  const rest = [...side([item.detail], Boolean(item.detailOwn)), ...side([item.verb, ...item.keywords, SECTION_LABEL[item.section]], false)];
  if (titles.some((t) => t === query)) return Match.Exact;
  if (titles.some((t) => t.startsWith(query))) return Match.Prefix;
  if (titles.some((t) => words(t).some((w) => w.startsWith(query)))) return Match.WordPrefix;
  const parts = words(query);
  const all = [...titles, ...rest].flatMap(words);
  if (parts.length && parts.every((p) => all.some((w) => w.startsWith(p)))) return Match.WordsPrefix;
  const text = [...titles, ...rest].join(' ');
  if (titles.some((t) => t.includes(query)) || parts.every((p) => text.includes(p))) return Match.Contains;
  if (query.length >= 2 && titles.some((t) => fuzzy(query, t))) return Match.Fuzzy;
  return Match.None;
}

/** A section's items, in order. */
export interface Shown {
  section: PaletteSection;
  items: PaletteItem[];
}

/** Fuzzy matches show only when fewer real matches than this were found. */
const FUZZY_ONLY_BELOW = 5;

/** How many rows a section shows for a query, and with an empty one. */
const CAP = { query: 5, empty: 5, actions: 8 };

/** Adds `id` at the front of the recent list, once, keeping `cap`. */
export function pushRecent(list: readonly string[], id: string, cap = 8): string[] {
  return [id, ...list.filter((x) => x !== id)].slice(0, cap);
}

/**
 * The ranked items for `query`: strong matches (exact, prefix, a word's prefix) first, then the
 * recently chosen, then the rest; among equals the stronger match, the more recent choice, the
 * newer chat, then the shorter title.
 */
export function rank(items: readonly PaletteItem[], query: string, recent: readonly string[], tr: Translate): PaletteItem[] {
  const q = fold(query.trim());
  const scored = items.map((item) => ({ item, match: matchItem(item, q, tr), recentAt: recent.indexOf(item.id) })).filter((s) => s.match !== Match.None);
  const group = (s: (typeof scored)[number]) => (s.match >= STRONG ? 0 : s.recentAt >= 0 ? 1 : 2);
  const recency = (i: number) => (i < 0 ? Number.MAX_SAFE_INTEGER : i);
  scored.sort((a, b) => group(a) - group(b) || b.match - a.match || recency(a.recentAt) - recency(b.recentAt) || (b.item.at ?? 0) - (a.item.at ?? 0) || a.item.title.length - b.item.title.length);
  return scored.map((s) => s.item);
}

/** `#tag`: the chats with a tag starting so, newest first. */
function tagged(items: readonly PaletteItem[], tag: string): Shown[] {
  const found = items.filter((i) => i.section === 'chats' && (i.tags ?? []).some((t) => fold(t).startsWith(tag))).sort((a, b) => (b.at ?? 0) - (a.at ?? 0));
  return found.length ? [{ section: 'chats', items: found.slice(0, 30) }] : [];
}

/** What an empty query shows: recent choices, pinned chats, the newest chats and a few actions. */
function emptySections(items: readonly PaletteItem[], recent: readonly string[]): Shown[] {
  const byId = new Map(items.map((i) => [i.id, i]));
  const recentItems = recent
    .flatMap((id) => byId.get(id) ?? [])
    .filter((i) => !i.current)
    .slice(0, CAP.empty);
  const taken = new Set(recentItems.map((i) => i.id));
  const pinned = items.filter((i) => i.pinned && !taken.has(i.id)).slice(0, CAP.empty);
  pinned.forEach((i) => taken.add(i.id));
  const chats = items
    .filter((i) => i.section === 'chats' && !i.queryOnly && !taken.has(i.id))
    .sort((a, b) => (b.at ?? 0) - (a.at ?? 0))
    .slice(0, CAP.empty);
  const actions = items.filter((i) => i.suggested && !taken.has(i.id)).slice(0, CAP.actions);
  const out: Shown[] = [
    { section: 'recent', items: recentItems },
    { section: 'pinned', items: pinned },
    { section: 'chats', items: chats },
    { section: 'actions', items: actions },
  ];
  return out.filter((s) => s.items.length);
}

/**
 * The sections the palette shows for `query`. With words, each section holds its best matches,
 * and sections come in the order of their best match, so the first row is the best overall.
 */
export function paletteSections(items: readonly PaletteItem[], query: string, recent: readonly string[], tr: Translate): Shown[] {
  const q = query.trim();
  if (!q) return emptySections(items, recent);
  if (q.startsWith('#')) return tagged(items, fold(q.slice(1)));
  const ranked = rank(items, q, recent, tr);
  // Fuzzy matches only fill a short list: next to enough real matches they are noise.
  const real = ranked.filter((i) => matchItem(i, fold(q), tr) > Match.Fuzzy);
  const kept = real.length >= FUZZY_ONLY_BELOW ? real : ranked;
  const out = new Map<PaletteSection, PaletteItem[]>();
  for (const item of kept) {
    const list = out.get(item.section) ?? [];
    if (list.length < CAP.query) list.push(item);
    out.set(item.section, list);
  }
  return [...out].map(([section, list]) => ({ section, items: list }));
}

/** What the items are built from: the window's state, read by the caller. */
export interface PaletteInput {
  conversations: readonly ConversationSummary[];
  projects: readonly Project[];
  agents: readonly Agent[];
  tasks: readonly Task[];
  /** The open tasks of every list (R4.9), read when the palette opens; '' is the person's own. */
  todos: readonly TaskRef[];
  /** Where "New task" adds: the project on screen (its page or its chat), else the person's own list. */
  taskTarget: { projectId: string; name: string | null };
  /** The pillars the sidebar shows (`core/pillars.ts → palettePillars`). */
  pillars: readonly Pillar[];
  advanced: boolean;
  /** Privado's state; null while unknown (the action then says "Switch Private"). */
  privateOn: boolean | null;
  fullWidth: boolean;
  dark: boolean;
  settings: readonly { id: SettingId; section: SettingsSection; label: string; keywords: string; sectionLabel: string }[];
}

/** `sections` with `item` last among the actions (a section of its own when there is none). */
export function withAction(sections: readonly Shown[], item: PaletteItem | null): Shown[] {
  if (!item) return [...sections];
  const at = sections.findIndex((s) => s.section === 'actions');
  if (at < 0) return [...sections, { section: 'actions', items: [item] }];
  return sections.map((s, i) => (i === at ? { section: s.section, items: [...s.items, item] } : s));
}
