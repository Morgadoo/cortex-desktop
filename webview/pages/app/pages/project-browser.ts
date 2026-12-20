/** Visible project activity, without reading chat content. */
import type { Project, ConversationSummary, TasksOverview, CodeTask } from '../core/generated/ipc';
import { summaryOf } from '../core/tasks';
export function projectRows(projects: Project[], chats: ConversationSummary[], code: CodeTask[], overview: TasksOverview | null, query: string, alphabetical: boolean, locale: string) {
  const needle = query.trim().toLocaleLowerCase(locale);
  return projects
    .map((project) => {
      const tasks = summaryOf(overview, project.id);
      const visible = chats.filter((c) => c.projectId === project.id && !c.archived);
      const description = project.instructions.trim().split('\n')[0] ?? '';
      const agents = new Set([...project.agentIds, ...visible.map((c) => c.agentId).filter(Boolean)]).size;
      const mine = code.filter((t) => project.repoIds.includes(t.repoId) && !chats.some((c) => c.codeTaskId === t.id && c.runStart?.attribution && c.runStart.attribution.projectId !== project.id));
      const times = [tasks?.next?.changedAt, ...visible.map((c) => c.updatedAt), ...mine.map((t) => t.updatedAt)];
      const at = times.reduce<number>((last, t) => Math.max(last, Date.parse(t ?? '') || 0), 0);
      return { project, description, tasks, agents, at, chats: visible.length };
    })
    .filter((r) => [r.project.name, r.description].some((s) => s.toLocaleLowerCase(locale).includes(needle)))
    .sort((a, b) => (alphabetical ? 0 : b.at - a.at) || a.project.name.localeCompare(b.project.name, locale));
}
export function age(at: number, locale: string, now = Date.now()) {
  if (!at) return '—';
  const minutes = Math.max(0, Math.floor((now - at) / 60000));
  return new Intl.RelativeTimeFormat(locale, { style: 'short' }).format(-Math.floor(minutes / (minutes >= 1440 ? 1440 : minutes >= 60 ? 60 : 1)), minutes >= 1440 ? 'day' : minutes >= 60 ? 'hour' : 'minute');
}
