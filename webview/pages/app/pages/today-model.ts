/**
 * The Hoje (Today) start screen's model, without the window: which sections show, in which
 * order, with which items, and what an empty one teaches. It is built only from what the window
 * already holds plus two local reads (today's planned runs and calendar events), so it makes no
 * network call and costs nothing to rebuild on every change. "Needs you", "Working" and the
 * recent results are the Activity list's own rows (`activity-model.ts`, R6.18): one rule for
 * what needs the person, in one place. A confidential chat never lends its title (R5.10).
 */
import type { ConversationSummary, Project, Task, TodayCalendar } from '../core/generated/ipc';
import { activityList, type ActivityInput, type ActivityRow } from './activity-model';
import { homeSuggestions, type Place, type Suggestion } from '../core/welcome';

/** A run of a scheduled task still to come today, as `chat_task_calendar` lists it. */
export interface PlannedRun {
  taskId: string;
  at: string;
}

/** One line of the "Today" section: a planned run or a calendar event. */
export type TodayItem = { kind: 'run'; key: string; at: number; taskId: string; title: string; agentId: string | null } | { kind: 'event'; key: string; at: number; allDay: boolean; title: string; calendar: string };

/** An active project, with its latest chat (`null` title when that chat is confidential). */
export interface ProjectItem {
  project: Project;
  chatId: string | null;
  chatTitle: string | null;
  confidential: boolean;
  /** When its latest chat changed; 0 for a project with no chat yet. */
  at: number;
}

/** What an empty "Today" teaches: ask for a first reminder, or nothing is left today. */
export type TodayEmpty = 'firstReminder' | 'nothingLeft';

export type Section =
  | { id: 'needsYou'; rows: ActivityRow[]; total: number }
  | { id: 'working'; rows: ActivityRow[]; total: number }
  | { id: 'today'; items: TodayItem[]; more: number; empty: TodayEmpty | null; calendar: { readAt: number | null; unread: number; links: boolean } | null }
  | { id: 'projects'; items: ProjectItem[]; total: number }
  | { id: 'results'; rows: ActivityRow[] }
  | { id: 'start'; suggestions: Suggestion[] };

export type SectionId = Section['id'];

/** The sections a person may hide (Settings → Appearance, advanced): "Needs you" never hides. */
export interface Shown {
  today: boolean;
  projects: boolean;
  results: boolean;
}

export interface TodayInput {
  activity: ActivityInput;
  projects: readonly Project[];
  /** Today's planned runs still to come; `null` while they load (the section waits, it does not say "nothing"). */
  planned: readonly PlannedRun[] | null;
  /** Today's calendar events; `null` while they load. */
  calendar: TodayCalendar | null;
  advanced: boolean;
  shown: Shown;
  place: Place | '';
}

/** How many rows each section shows before "See all": few, so the screen stays calm. */
export const LIMITS = { needsYou: 3, working: 3, today: 6, projects: 3, results: 3 } as const;

/** Whether the person has made nothing yet: no chat, project, agent or scheduled task. */
export function freshStart(input: TodayInput): boolean {
  const a = input.activity;
  return !a.conversations.some((c) => !c.archived) && input.projects.length === 0 && a.agents.length === 0 && a.tasks.length === 0;
}

/** The projects by their latest chat, newest first; projects without chats after, in their order. */
export function activeProjects(projects: readonly Project[], conversations: readonly ConversationSummary[]): ProjectItem[] {
  const latest = new Map<string, ConversationSummary>();
  for (const c of conversations) {
    if (!c.projectId || c.archived) continue;
    const seen = latest.get(c.projectId);
    if (!seen || c.updatedAt > seen.updatedAt) latest.set(c.projectId, c);
  }
  const items = projects.map((project, order) => {
    const chat = latest.get(project.id);
    return {
      item: {
        project,
        chatId: chat?.id ?? null,
        chatTitle: chat && !chat.confidential ? chat.title : null,
        confidential: Boolean(chat?.confidential),
        at: chat ? Date.parse(chat.updatedAt) || 0 : 0,
      },
      order,
    };
  });
  items.sort((a, b) => b.item.at - a.item.at || a.order - b.order);
  return items.map((i) => i.item);
}

/** Today's planned runs and events in one list: day-long events first, then by time. */
export function todayItems(planned: readonly PlannedRun[], tasks: readonly Task[], calendar: TodayCalendar | null): TodayItem[] {
  const byId = new Map(tasks.map((t) => [t.id, t]));
  const items: TodayItem[] = [];
  for (const run of planned) {
    const task = byId.get(run.taskId);
    if (!task) continue;
    items.push({ kind: 'run', key: `run:${run.taskId}:${run.at}`, at: Date.parse(run.at), taskId: task.id, title: task.title, agentId: task.agentId });
  }
  for (const [i, e] of (calendar?.events ?? []).entries()) {
    items.push({ kind: 'event', key: `event:${i}:${e.at}`, at: Date.parse(e.at), allDay: e.allDay, title: e.title, calendar: e.calendar });
  }
  const allDay = (i: TodayItem) => i.kind === 'event' && i.allDay;
  return items.sort((a, b) => Number(allDay(b)) - Number(allDay(a)) || a.at - b.at);
}

function todaySection(input: TodayInput): Section | null {
  if (input.planned === null || input.calendar === null) return null;
  const all = todayItems(input.planned, input.activity.tasks, input.calendar);
  const links = input.calendar.linksReadAt !== null || input.calendar.linksUnread > 0;
  const calendar = input.calendar.connected ? { readAt: input.calendar.linksReadAt ? Date.parse(input.calendar.linksReadAt) : null, unread: input.calendar.linksUnread, links } : null;
  // Nothing scheduled and no calendar: teach the first reminder. Something scheduled, just not
  // today: say so in one line.
  const empty: TodayEmpty | null = all.length ? null : input.activity.tasks.length === 0 && !input.calendar.connected ? 'firstReminder' : 'nothingLeft';
  return { id: 'today', items: all.slice(0, LIMITS.today), more: Math.max(0, all.length - LIMITS.today), empty, calendar };
}

/**
 * The sections to draw, in order: what needs the person first (it blocks their agents), then
 * what runs now (advanced only), today, the active projects and the recent results. A fresh
 * profile gets one "Get started" section instead of a column of empty ones. Hidden: an empty
 * "Needs you" and "Working" (quiet until needed), a section the person turned off, recent
 * results when there are agents but nothing finished this week.
 */
export function todaySections(input: TodayInput, now: number): Section[] {
  const groups = activityList(input.activity, now);
  const sections: Section[] = [];
  if (groups.needsYou.length) sections.push({ id: 'needsYou', rows: groups.needsYou.slice(0, LIMITS.needsYou), total: groups.needsYou.length });
  if (freshStart(input)) {
    sections.push({ id: 'start', suggestions: homeSuggestions(input.place) });
    return sections;
  }
  if (input.advanced && groups.working.length) sections.push({ id: 'working', rows: groups.working.slice(0, LIMITS.working), total: groups.working.length });
  if (input.shown.today) {
    const today = todaySection(input);
    if (today) sections.push(today);
  }
  if (input.shown.projects) {
    const projects = activeProjects(input.projects, input.activity.conversations);
    sections.push({ id: 'projects', items: projects.slice(0, LIMITS.projects), total: projects.length });
  }
  if (input.shown.results) {
    // The results of runs: an agent's or a scheduled task's, newest first (R6.8 reports).
    const results = groups.done.filter((r) => r.source === 'agent' || r.source === 'scheduled');
    if (results.length || input.activity.agents.length === 0) sections.push({ id: 'results', rows: results.slice(0, LIMITS.results) });
  }
  return sections;
}

/** Midnight to the last second of the local day of `now`, and that day as `YYYY-MM-DD`. */
export function dayWindow(now: Date): { from: Date; to: Date; day: string } {
  const from = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  const to = new Date(now.getFullYear(), now.getMonth(), now.getDate(), 23, 59, 59);
  const pad = (n: number) => String(n).padStart(2, '0');
  return { from, to, day: `${from.getFullYear()}-${pad(from.getMonth() + 1)}-${pad(from.getDate())}` };
}

/** The two local reads Hoje makes; the only backend calls it adds. */
export type TodayCommand = 'chat_task_calendar' | 'chat_calendar_today';

export interface TodayReads {
  planned: PlannedRun[];
  calendar: TodayCalendar;
}

/**
 * Reads today's planned runs and calendar events through `invoke`, from this computer only. A
 * failed read counts as empty, so the screen still draws.
 */
export async function readToday(invoke: <T>(command: TodayCommand, args: Record<string, unknown>) => Promise<T>, now: Date): Promise<TodayReads> {
  const { from, to, day } = dayWindow(now);
  const none: TodayCalendar = { connected: false, events: [], linksReadAt: null, linksUnread: 0 };
  const [planned, calendar] = await Promise.all([
    invoke<PlannedRun[]>('chat_task_calendar', { from: from.toISOString(), to: to.toISOString() }).catch(() => [] as PlannedRun[]),
    invoke<TodayCalendar>('chat_calendar_today', { from: from.toISOString(), to: to.toISOString(), day }).catch(() => none),
  ]);
  return { planned, calendar };
}
