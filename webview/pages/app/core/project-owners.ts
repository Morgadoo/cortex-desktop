/** Shared ownership and list selectors. A filter is only a view, never a creation default. */
import type { Project, ConversationSummary, Repo } from './generated/ipc';
import { state } from './state';

export type Resource = 'repoIds' | 'agentIds';
export const noProject = ':none';
export function listScope() {
  const v = state.view;
  return v.kind === 'page' || v.kind === 'home' ? v.scope : undefined;
}
export function matchesScope(owner: string | null | undefined, scope?: string) {
  return !scope || (owner ?? noProject) === scope;
}
export function ownerOf(key: Resource, id: string, projects = state.projects) {
  return projects.find((p) => p[key].includes(id));
}
export function projectLabel(p: Project | undefined, projects = state.projects) {
  if (!p) return 'No project';
  return projects.some((other) => other.id !== p.id && other.name === p.name) ? [p.icon, p.name, p.id.slice(0, 8)].filter(Boolean).join(' · ') : p.name;
}
export function grouped<T extends { id: string }>(items: T[], key: Resource, scope?: string, projects = state.projects) {
  const buckets = new Map<Project | undefined, T[]>();
  for (const item of items) {
    const p = ownerOf(key, item.id, projects);
    if (!matchesScope(p?.id, scope)) continue;
    const bucket = buckets.get(p) ?? [];
    bucket.push(item);
    buckets.set(p, bucket);
  }
  return [...buckets];
}
export function projectTargets(project: Pick<Project, 'repoIds'>, repos: Repo[]) {
  const choices = repos.filter((r) => project.repoIds.includes(r.id));
  return { choices, selected: choices.length === 1 ? choices[0]!.id : '' };
}
export function projectRuns(project: Project, chats: ConversationSummary[]) {
  return chats.filter((c) => c.runStart?.attribution?.projectId === project.id || (!c.runStart?.attribution && c.projectId === project.id && !!c.agentId && project.agentIds.includes(c.agentId)));
}
export function recentProjects(projects: Project[], history = state.history) {
  const recent = [...history].reverse().flatMap((v) => (v.kind === 'project' ? [v.id] : []));
  const rank = (id: string) => (recent.includes(id) ? recent.indexOf(id) : Infinity);
  return [...projects].sort((a, b) => rank(a.id) - rank(b.id) || a.name.localeCompare(b.name));
}

export function otherRuns(runs: ConversationSummary[], chats: ConversationSummary[]) {
  const shown = new Set(chats.map((c) => c.id));
  return runs.filter((c) => !c.codeTaskId && !shown.has(c.id));
}
