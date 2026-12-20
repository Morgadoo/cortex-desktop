/** Visible project activity, without reading chat content. */
import type { Project, ConversationSummary, TasksOverview, CodeTask } from '../core/generated/ipc';
export function projectRows(projects: Project[], chats: ConversationSummary[], code: CodeTask[], overview: TasksOverview | null, query: string, alphabetical: boolean, locale: string) {
  const needle = query.trim().toLocaleLowerCase(locale);
  const summaries = new Map(overview?.lists.map((list) => [list.projectId, list]));
  const visibleByProject = new Map<string, ConversationSummary[]>();
  // Even an archived chat can attribute a task to another project. Conflicting
  // attributions exclude it everywhere, just as checking every chat would.
  const owner = new Map<string, string | null>();
  for (const chat of chats) {
    if (chat.projectId !== null && !chat.archived) {
      const group = visibleByProject.get(chat.projectId);
      if (group) group.push(chat);
      else visibleByProject.set(chat.projectId, [chat]);
    }
    const attribution = chat.runStart?.attribution;
    if (chat.codeTaskId != null && attribution) {
      const previous = owner.get(chat.codeTaskId);
      owner.set(chat.codeTaskId, previous === undefined || previous === attribution.projectId ? attribution.projectId : null);
    }
  }
  return projects
    .map((project) => {
      const tasks = summaries.get(project.id);
      const visible = visibleByProject.get(project.id) ?? [];
      const description = project.instructions.trim().split('\n')[0] ?? '';
      const agents = new Set([...project.agentIds, ...visible.map((c) => c.agentId).filter(Boolean)]).size;
      const mine = code.filter((t) => project.repoIds.includes(t.repoId) && (!owner.has(t.id) || owner.get(t.id) === project.id));
      const times = [tasks?.next?.changedAt, ...visible.map((c) => c.updatedAt), ...mine.map((t) => t.updatedAt)];
      const at = times.reduce<number>((last, t) => Math.max(last, Date.parse(t ?? '') || 0), 0);
      return { project, description, tasks, agents, at, chats: visible.length };
    })
    .filter((r) => [r.project.name, r.description].some((s) => s.toLocaleLowerCase(locale).includes(needle)))
    .sort((a, b) => (alphabetical ? 0 : b.at - a.at) || a.project.name.localeCompare(b.project.name, locale));
}
export function age(at: number, locale: string, now = Date.now(), formatter = new Intl.RelativeTimeFormat(locale, { style: 'short' })) {
  if (!at) return '—';
  const minutes = Math.max(0, Math.floor((now - at) / 60000));
  return formatter.format(-Math.floor(minutes / (minutes >= 1440 ? 1440 : minutes >= 60 ? 60 : 1)), minutes >= 1440 ? 'day' : minutes >= 60 ? 'hour' : 'minute');
}
