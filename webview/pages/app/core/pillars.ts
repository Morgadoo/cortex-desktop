/**
 * The sidebar's navigation by pillars (roadmap R2.6, report 04 §3.2): which entries it shows under
 * which conditions, which pillar a view belongs to, and where choosing a pillar goes. No DOM here,
 * so the rules are unit-tested; `shell/sidebar.ts` draws what this module says.
 */
import type { Page, View } from './state';

/** The four pillars of the canonical vision, in its order. */
export type Pillar = 'chat' | 'projects' | 'code' | 'agents';
export const PILLARS: readonly Pillar[] = ['chat', 'projects', 'code', 'agents'];

/** Whether a name is a pillar's (the shortcuts that open one are named after it). */
export function isPillar(name: string): name is Pillar {
  return (PILLARS as readonly string[]).includes(name);
}

/** The entries at the foot of the navigation: the two hubs, then Settings. */
export type BottomEntry = 'library' | 'connections' | 'settings';
export const BOTTOM_ENTRIES: readonly BottomEntry[] = ['library', 'connections', 'settings'];

/** What decides whether the Code entry shows. */
export interface NavConditions {
  /** "Show advanced options" is on. */
  advanced: boolean;
  /** "I'm a programmer" was turned on in the welcome. */
  programmer: boolean;
  /** How many Code sessions (chats with a working folder) exist. */
  codeSessions: number;
}

/**
 * Whether the Code entry shows: the one place this is decided (R2.7 refines it here). The Code
 * pillar itself always works; only its entry is hidden.
 */
export function codeVisible(c: NavConditions): boolean {
  return c.advanced || c.programmer || c.codeSessions > 0;
}

/**
 * The navigation the sidebar draws: the pillars, with Code only when it is visible or in use (the
 * place the user is in is always shown), and the entries at the foot.
 */
export function navEntries(c: NavConditions, current: Pillar): { pillars: Pillar[]; bottom: readonly BottomEntry[] } {
  const code = codeVisible(c) || current === 'code';
  return { pillars: PILLARS.filter((p) => p !== 'code' || code), bottom: BOTTOM_ENTRIES };
}

/** What a chat needs to say which pillar it belongs to. */
export interface ChatPlace {
  id: string;
  workdir?: string | null;
  projectId?: string | null;
  agentId?: string | null;
}

/** Pages that belong to a pillar; the others (Library's, Connections) keep the pillar in use. */
const PAGE_PILLAR: Partial<Record<Page, Pillar>> = { agents: 'agents', scheduled: 'agents', projects: 'projects', chats: 'chat' };

/**
 * The pillar a view belongs to, or `null` for a view outside the pillars (it keeps the one in
 * use). A working folder wins over an agent, and an agent over a project.
 */
export function pillarOf(view: View, chats: readonly ChatPlace[]): Pillar | null {
  switch (view.kind) {
    case 'home':
      return view.code ? 'code' : view.agentId ? 'agents' : view.projectId ? 'projects' : 'chat';
    case 'chat': {
      const c = chats.find((x) => x.id === view.id);
      if (!c) return null;
      return c.workdir ? 'code' : c.agentId ? 'agents' : c.projectId ? 'projects' : 'chat';
    }
    case 'agent':
      return 'agents';
    case 'compare':
      return 'chat';
    case 'page':
      return PAGE_PILLAR[view.page] ?? null;
  }
}

/** Where choosing a pillar goes. */
export function pillarView(pillar: Pillar): View {
  switch (pillar) {
    case 'chat':
      return { kind: 'home' };
    case 'projects':
      return { kind: 'page', page: 'projects' };
    case 'code':
      return { kind: 'home', code: true };
    case 'agents':
      return { kind: 'page', page: 'agents' };
  }
}

/** Library's pages, in the order of its tabs (the former "Context" items, until R2.10). */
export const LIBRARY_PAGES: readonly Page[] = ['knowledge', 'skills', 'libraries', 'workflows', 'resources', 'apps'];

export function isLibraryPage(view: View): boolean {
  return view.kind === 'page' && LIBRARY_PAGES.includes(view.page);
}
