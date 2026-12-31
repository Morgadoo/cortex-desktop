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

/**
 * What decides whether the Code entry shows: the canonical vision's three ways (R2.7). Read once,
 * by `shell/nav.ts → navConditions()`, for the sidebar and Ctrl+K alike.
 */
export interface NavConditions {
  /** "Show advanced options" is on. */
  advanced: boolean;
  /** "I'm a programmer" is on (the welcome's last step, or Settings → Profile). */
  programmer: boolean;
  /**
   * How many Code sessions exist: the canon's "opens a repository", since a folder is opened for
   * code work only by starting a Code session in it (design D1 of `code-entry-visibility`).
   */
  codeSessions: number;
}

/**
 * Whether the Code entry shows: the one place this is decided. The Code pillar itself always
 * works; only its entry is hidden.
 */
export function codeVisible(c: NavConditions): boolean {
  return c.advanced || c.programmer || c.codeSessions > 0;
}

/**
 * The Code sessions among the chats: those with a working folder. Archived ones count, since they
 * still exist; a Code session in a plain folder counts as much as one in a Git repository.
 */
export function codeSessionCount(chats: readonly { workdir?: string | null }[]): number {
  return chats.filter((c) => c.workdir).length;
}

/**
 * The navigation the sidebar draws: the pillars, with Code only when it is visible or in use (the
 * place the user is in is always shown), and the entries at the foot.
 */
export function navEntries(c: NavConditions, current: Pillar): { pillars: Pillar[]; bottom: readonly BottomEntry[] } {
  const code = codeVisible(c) || current === 'code';
  return { pillars: PILLARS.filter((p) => p !== 'code' || code), bottom: BOTTOM_ENTRIES };
}

/**
 * The pillars Ctrl+K offers: the ones the sidebar shows, so the palette never advertises a
 * hidden Code entry (the shortcut still opens it).
 */
export function palettePillars(c: NavConditions, current: Pillar): Pillar[] {
  return navEntries(c, current).pillars;
}

/** What a chat needs to say which pillar it belongs to. */
export interface ChatPlace {
  id: string;
  workdir?: string | null;
  projectId?: string | null;
  agentId?: string | null;
}

/** Pages that belong to a pillar; the others (Library's, Connections) keep the pillar in use. */
const PAGE_PILLAR: Partial<Record<Page, Pillar>> = { agents: 'agents', scheduled: 'agents', activity: 'agents', projects: 'projects', chats: 'chat', packages: 'code' };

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
    case 'run':
      return 'agents';
    case 'board':
      return 'code';
    case 'project':
      return 'projects';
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

/** Whether the view is the Library (any of its tabs): the sidebar marks Library current there. */
export function isLibraryPage(view: View): boolean {
  return view.kind === 'page' && view.page === 'library';
}
