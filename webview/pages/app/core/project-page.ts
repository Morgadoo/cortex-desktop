/**
 * The project page (Projetos pillar, roadmap R4.1, report 08 §4.4): its tabs, Tasks first (R4.9),
 * the view that shows it, which chats and facts belong to a project, and the keys that move along
 * the tab row. No DOM here, so the rules are unit-tested; `pages/project-home.ts` draws what this
 * module says.
 */
import { projectOpensAtNotebook } from './prefs';
import { navigate, type View } from './state';
import type { ProjectCitation } from './project-citations';

/** The page's tabs: Tarefas, Caderno, Decisões, Ficheiros, Chats, Memórias. */
export type ProjectTab = 'tasks' | 'notebook' | 'decisions' | 'files' | 'chats' | 'memories';

export interface ProjectTabDef {
  id: ProjectTab;
  label: string;
  icon: string;
}

/**
 * The tabs: what there is to do first (R4.9), then the canon's order (report 08 §4.4, R4's "Feito
 * quando"). A later package adds a tab here, and TypeScript then asks for its panel in
 * `pages/project-home.ts → PANELS`.
 */
export const PROJECT_TABS: readonly ProjectTabDef[] = [
  { id: 'tasks', label: 'Tasks', icon: 'checklist' },
  { id: 'notebook', label: 'Notebook', icon: 'book' },
  { id: 'decisions', label: 'Decisions', icon: 'check' },
  { id: 'files', label: 'Files', icon: 'files' },
  { id: 'chats', label: 'Chats', icon: 'chat' },
  { id: 'memories', label: 'Memories', icon: 'brain' },
];

/**
 * Where a project opens: what there is to do and its next step (R4.9), or its notebook (R4.3)
 * for the person who chose that in the project's settings.
 */
export function defaultTab(): ProjectTab {
  return projectOpensAtNotebook.get() ? 'notebook' : 'tasks';
}

/** The view of a project's page at `tab`. */
export function projectView(id: string, tab: ProjectTab = defaultTab()): View {
  return { kind: 'project', id, tab };
}

/** Opens a project's page: the one way every module does it. Recorded, so Back walks tabs. */
export function openProject(id: string, tab?: ProjectTab, citation?: ProjectCitation) {
  navigate(citation ? { kind: 'project', id, tab: citation.tab, citation } : projectView(id, tab));
}

/** A dated task link, including a task folded under Completed. */
export function openProjectTask(id: string, taskId: string) {
  navigate({ kind: 'project', id, tab: 'tasks', taskId });
}

/** The project's chats that are not archived, newest first. */
export function projectChats<C extends { projectId: string | null; archived: boolean; updatedAt: string }>(chats: readonly C[], id: string): C[] {
  return chats.filter((c) => c.projectId === id && !c.archived).sort((a, b) => Date.parse(b.updatedAt) - Date.parse(a.updatedAt));
}

/** A memory's scope when it applies only in this project (as the `remember` tool files it). */
export function projectScope(id: string): string {
  return `project:${id}`;
}

/** The facts that apply only in this project, newest first. */
export function projectMemories<M extends { scope?: string | null; createdAt: string }>(items: readonly M[], id: string): M[] {
  const scope = projectScope(id);
  return items.filter((m) => m.scope === scope).sort((a, b) => Date.parse(b.createdAt) - Date.parse(a.createdAt));
}

/**
 * Where a key moves the focus in a row of `count` tabs from `at`: ← and → wrap, Home and End go to
 * the ends; `null` for any other key (Enter and Space open the tab through its button).
 */
export function nextTab(key: string, at: number, count: number): number | null {
  if (count <= 0) return null;
  switch (key) {
    case 'ArrowRight':
      return (at + 1) % count;
    case 'ArrowLeft':
      return (at - 1 + count) % count;
    case 'Home':
      return 0;
    case 'End':
      return count - 1;
    default:
      return null;
  }
}

/** Whether the project's page, or a new chat in it, is on screen: the sidebar marks its row. */
export function isProjectShown(view: View, id: string): boolean {
  return (view.kind === 'project' && view.id === id) || (view.kind === 'home' && view.projectId === id);
}
