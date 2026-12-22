/**
 * The Hoje (Today) start screen's sections, under the greeting and the message box: what needs
 * the person, today's runs, events and open tasks, the active projects, tomorrow and the recent
 * results (`today-model.ts` decides which show). It redraws from the state on every change and
 * reads today's and tomorrow's planned runs and today's calendar events once per day, again when
 * the scheduled tasks change,
 * and when the person refreshes a linked calendar; and the task lists' overview (R4.9) whenever a
 * list changes: all from this computer.
 */
import { avatar } from '../ui/agent-avatar';
import { api } from '../core/api';
import { call, invoke, reported } from '../core/call';
import { refusalText } from '../core/tasks';
import type { TasksOverview, TodayCalendar } from '../core/generated/ipc';
import { changed, navigate, state } from '../core/state';
import { homeShowsDays, homeShowsProjects, homeShowsResults, homeShowsToday, homeShowsTomorrow, showAdvanced } from '../core/prefs';
import { ActivityDays } from './activity-days';
import { daysAgo, timeLabel } from '../core/clock';
import { plural } from '../core/plural';
import { interfaceLanguage } from '../core/i18n';
import { openProject } from '../core/project-page';
import { workPlace } from '../core/welcome';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { button } from '../ui/ui';
import { toast } from '../ui/overlay';
import { projectIcon } from '../ui/project-icon';
import { activityInput, actionButton, loadScheduled, NOTE, openRow, SOURCE, STATUS } from './activity';
import { problemText, type ActivityRow } from './activity-model';
import { newAgent } from './agents';
import { newProject } from './projects';
import { readToday, todaySections, type PlannedRun, type ProjectItem, type Section, type TodayItem } from './today-model';
import { openRecordedTarget, readRecordedOutputs } from './recorded-navigation';
import { recordedOutputStrip, routineOutputKey } from './recorded-output-strip';
import type { RecordedIdentity, RoutineOutputView } from './recorded-results-model';
import {
  activateTodayResult,
  clearTodayResultReturn,
  collapseTodayResults,
  expandTodayResults,
  findTodayRoutineRow,
  sameTodayRoutineIdentity,
  todayLessKey,
  todayLessKeyForIdentityKey,
  todayRecordedOutputViews,
  todayResultFocusKey,
  todayRoutineIdentity,
  todayRoutineIdentityKey,
  todayToggleKey,
  todayToggleKeyForIdentityKey,
  TodayResultReadTracker,
  TodayResultsVisitStore,
  type TodayResultReadToken,
  type TodayResultReturnTarget,
  type TodayResultsVisitState,
} from './today-results-model';

/** Puts a message in the message box, for the person to finish and send. */
export type Fill = (text: string) => void;

/** The example a first reminder starts from: the assistant adds a task that notifies at that time (R4.9). */
const REMINDER_EXAMPLE = 'Remind me today at 17:00 to call Ana';

/** Expansion belongs to a history entry, not to a page name or a row's position. */
const todayResultVisits = new TodayResultsVisitStore();

interface TodayActivityResult {
  identity: RecordedIdentity;
  controls: HTMLElement;
  onActivate: (resultKey: string) => void;
}

interface TodayResultFocusSnapshot {
  identityKey: string;
  resultKey: string;
}

/** Today's date as the interface language writes it: "quinta-feira, 17 de dezembro". */
export function dateLine(now = new Date()): string {
  return new Intl.DateTimeFormat(interfaceLanguage(), { weekday: 'long', day: 'numeric', month: 'long' }).format(now);
}

/** When the linked calendars were last read, as one sentence. */
function calendarRead(unread: number, at: number | null): string {
  if (unread || at === null) return 'Calendar not read yet';
  if (new Date(at).toDateString() === new Date().toDateString()) return `Calendar read at ${timeLabel(at)}`;
  return `Calendar read on ${new Date(at).toLocaleDateString(interfaceLanguage(), { day: 'numeric', month: 'numeric' })}`;
}

function heading(text: string, extra?: HTMLElement | null): HTMLElement {
  return h('div', { class: 'today-heading' }, h('h2', {}, text), extra ?? null);
}

/** A section's quiet link to its full list. */
function seeAll(label: string, go: () => void): HTMLElement {
  return h('button', { class: 'btn btn-link btn-sm today-see-all', on: { click: go } }, label);
}

/** One line that teaches the next step, with its one action. */
function teach(text: string, action: HTMLElement): HTMLElement {
  return h('div', { class: 'today-teach' }, h('p', {}, text), action);
}

function activityLine(row: ActivityRow, result?: TodayActivityResult | null): HTMLElement {
  const confidential = row.title === null && Boolean(row.conversationId && state.conversations.find((c) => c.id === row.conversationId)?.confidential);
  const title = row.title ?? (confidential ? 'A confidential chat' : 'Untitled chat');
  // Translated in pieces the interface already has: the source's label and the time apart.
  const detail = row.detail
    ? h('span', { class: 'today-detail', title: row.kind === 'limit' ? row.detail : undefined }, row.detail)
    : row.kind === 'finished'
      ? h('span', { class: 'today-detail' }, h('span', {}, SOURCE[row.source].label), h('span', { class: 'today-when' }, daysAgo(row.at)), h('span', { class: 'today-when' }, timeLabel(row.at)))
      : row.problem
        ? h('span', { class: 'today-detail activity-problem' }, problemText(row.problem))
        : row.runId
          ? // A run started outside the window says where (R6.25): "In the terminal · Working".
            h('span', { class: 'today-detail' }, h('span', {}, SOURCE[row.source].label), h('span', { class: 'today-when' }, row.note ? NOTE[row.note] : STATUS[row.kind]))
          : h('span', { class: 'today-detail' }, STATUS[row.kind]);
  const action = actionButton(row, result ? () => result.onActivate(row.action) : undefined);
  if (result) action.dataset.resultKey = row.action;
  return h(
    'div',
    {
      class: `today-row ${row.kind}`,
      role: 'button',
      tabindex: 0,
      'data-today': row.key,
      'data-today-result-row': result ? todayRoutineIdentityKey(result.identity) : undefined,
      on: {
        click: () => {
          result?.onActivate('row');
          openRow(row);
        },
        // Recorded child native buttons own Enter; ordinary rows keep their existing behavior.
        keydown: (e: KeyboardEvent) => {
          if (e.key !== 'Enter' || (result && e.target !== e.currentTarget)) return;
          result?.onActivate('row');
          openRow(row);
        },
      },
    },
    state.agents.filter((a) => a.id === row.agentId).map((a) => avatar(a))[0] ?? h('span', { class: 'today-icon' }, icon(SOURCE[row.source].icon, 16)),
    h('div', { class: 'today-text' }, h('strong', { class: row.title ? 'no-translate' : '' }, title), detail, result?.controls ?? null),
    action
  );
}

function needsYou(s: Extract<Section, { id: 'needsYou' }>): HTMLElement {
  const more = s.total > s.rows.length ? seeAll(plural(s.total, { one: 'See all {0} in Activity', other: 'See all {0} in Activity' }), () => navigate({ kind: 'page', page: 'activity' })) : null;
  return h(
    'section',
    { class: 'today-section needs-you', 'data-section': 'needsYou' },
    heading('Needs you', more),
    h(
      'div',
      { class: 'today-rows' },
      s.rows.map((row) => activityLine(row))
    )
  );
}

function working(s: Extract<Section, { id: 'working' }>): HTMLElement {
  const more = s.total > s.rows.length ? seeAll('Open Activity', () => navigate({ kind: 'page', page: 'activity' })) : null;
  return h(
    'section',
    { class: 'today-section', 'data-section': 'working' },
    heading('Working', more),
    h(
      'div',
      { class: 'today-rows' },
      s.rows.map((row) => activityLine(row))
    )
  );
}

/** What a task line says where a time would be: due, late, or simply open. */
function taskWhen(item: Extract<TodayItem, { kind: 'task' }>, tomorrow: boolean): string {
  if (item.timed) return timeLabel(item.at);
  if (item.overdue) return 'Overdue';
  if (item.undated) return 'To do';
  return tomorrow ? 'Due tomorrow' : 'Due today';
}

/** A task due or reminding today (or tomorrow), or open: it opens its list, and Done ticks it. */
function taskLine(item: Extract<TodayItem, { kind: 'task' }>, tomorrow = false): HTMLElement {
  const project = item.projectId ? state.projects.find((p) => p.id === item.projectId) : undefined;
  const open = () => (item.projectId ? openProject(item.projectId, 'tasks') : navigate({ kind: 'page', page: 'projects' }));
  const done = button({ variant: 'secondary', size: 'sm', icon: 'check', label: 'Mark as done', onClick: () => void reported(api.setTaskDone(item.projectId, item.taskId, true), refusalText).catch(() => undefined) });
  done.addEventListener('click', (e) => e.stopPropagation());
  return h(
    'div',
    { class: `today-row task${item.overdue ? ' overdue' : ''}`, role: 'button', tabindex: 0, 'data-today': item.key, on: { click: open, keydown: (e: KeyboardEvent) => e.key === 'Enter' && e.target === e.currentTarget && open() } },
    h('span', { class: 'today-time' }, taskWhen(item, tomorrow)),
    h('div', { class: 'today-text' }, h('strong', { class: 'no-translate' }, item.title), project ? h('span', { class: 'today-detail no-translate' }, project.name) : h('span', { class: 'today-detail' }, 'Your tasks')),
    done
  );
}

function todayLine(item: TodayItem, tomorrow = false): HTMLElement {
  if (item.kind === 'task') return taskLine(item, tomorrow);
  if (item.kind === 'event') {
    return h(
      'div',
      { class: 'today-row event', 'data-today': item.key },
      h('span', { class: 'today-time' }, item.allDay ? 'All day' : timeLabel(item.at)),
      h('div', { class: 'today-text' }, h('strong', { class: 'no-translate' }, item.title), h('span', { class: 'today-detail no-translate' }, item.calendar))
    );
  }
  const agent = item.agentId ? state.agents.find((a) => a.id === item.agentId) : undefined;
  const open = () => navigate({ kind: 'page', page: 'scheduled' });
  return h(
    'div',
    { class: 'today-row run', role: 'button', tabindex: 0, 'data-today': item.key, on: { click: open, keydown: (e: KeyboardEvent) => e.key === 'Enter' && open() } },
    h('span', { class: 'today-time' }, timeLabel(item.at)),
    agent ? avatar(agent) : null,
    h('div', { class: 'today-text' }, h('strong', { class: 'no-translate' }, item.title), agent ? h('span', { class: 'today-detail no-translate' }, agent.name) : h('span', { class: 'today-detail' }, 'Routine'))
  );
}

function today(s: Extract<Section, { id: 'today' }>, fill: Fill, refresh: () => void): HTMLElement {
  // A linked calendar is read only when asked: say when, and offer to read it again.
  const cal = s.calendar;
  const read = cal?.links
    ? h(
        'span',
        { class: 'today-calendar-read' },
        h('span', { class: 'muted' }, calendarRead(cal.unread, cal.readAt)),
        h('button', { class: 'icon-btn small', title: 'Read the calendar again', 'aria-label': 'Read the calendar again', on: { click: refresh } }, icon('retry', 14))
      )
    : null;
  let body: HTMLElement;
  if (s.empty === 'firstReminder') body = teach('Nothing is scheduled today. Ask for a reminder and it shows here.', button({ variant: 'secondary', size: 'sm', label: 'Try it', onClick: () => fill(REMINDER_EXAMPLE) }));
  else if (s.empty === 'nothingLeft') body = teach('Nothing left for today. Add a task to a project, or ask for a reminder.', button({ variant: 'secondary', size: 'sm', label: 'Try it', onClick: () => fill(REMINDER_EXAMPLE) }));
  else
    body = h(
      'div',
      { class: 'today-rows' },
      s.items.map((i) => todayLine(i)),
      s.more ? h('p', { class: 'today-quiet' }, plural(s.more, { one: 'And {0} more today', other: 'And {0} more today' })) : null
    );
  return h('section', { class: 'today-section', 'data-section': 'today' }, heading('Today', read), body);
}

/** Tomorrow's routines and tasks: shown only when there is something (`today-model.ts`). */
function tomorrow(s: Extract<Section, { id: 'tomorrow' }>): HTMLElement {
  const more = s.more ? h('p', { class: 'today-quiet' }, plural(s.more, { one: 'And {0} more tomorrow', other: 'And {0} more tomorrow' })) : null;
  return h(
    'section',
    { class: 'today-section', 'data-section': 'tomorrow' },
    heading('Tomorrow'),
    h(
      'div',
      { class: 'today-rows' },
      s.items.map((i) => todayLine(i, true)),
      more
    )
  );
}

function projectLine(item: ProjectItem): HTMLElement {
  const p = item.project;
  const last = item.chatId ? (item.chatTitle ?? 'A confidential chat') : 'No chats yet';
  // The latest chat and when, on one line; the title is the person's own text.
  // The next step the person chose says more than the latest chat's title (R4.9).
  // How much is open says how much work is left (audit M1).
  const open = item.open ? h('span', { class: 'today-when' }, plural(item.open, { one: '{0} open task', other: '{0} open tasks' })) : null;
  const detail = h(
    'span',
    { class: 'today-detail' },
    item.next ? h('span', { class: 'today-next' }, icon('star', 12), h('span', { class: 'no-translate today-clip' }, item.next)) : h('span', { class: item.chatTitle ? 'no-translate today-clip' : 'today-clip' }, last),
    open,
    item.at ? h('span', { class: 'today-when' }, daysAgo(item.at)) : null,
    item.at ? h('span', { class: 'today-when' }, timeLabel(item.at)) : null
  );
  const go = () => openProject(p.id);
  const resume = item.chatId
    ? button({ variant: 'secondary', size: 'sm', label: 'Continue', onClick: () => navigate({ kind: 'chat', id: item.chatId! }) })
    : button({ variant: 'secondary', size: 'sm', label: 'New chat', onClick: () => navigate({ kind: 'home', projectId: p.id }) });
  resume.addEventListener('click', (e) => e.stopPropagation());
  return h(
    'div',
    { class: 'today-row project', role: 'button', tabindex: 0, 'data-today': `project:${p.id}`, on: { click: go, keydown: (e: KeyboardEvent) => e.key === 'Enter' && go() } },
    h('span', { class: 'today-icon' }, projectIcon(p.icon, 16)),
    h('div', { class: 'today-text' }, h('strong', { class: 'no-translate' }, p.name), detail),
    resume
  );
}

function projects(s: Extract<Section, { id: 'projects' }>): HTMLElement {
  const more = s.total > s.items.length ? seeAll('All projects', () => navigate({ kind: 'page', page: 'projects' })) : null;
  const body = s.items.length
    ? h('div', { class: 'today-rows' }, s.items.map(projectLine))
    : teach('Keep related chats, files and decisions together in a project.', button({ variant: 'secondary', size: 'sm', icon: 'plus', label: 'New project', onClick: () => void newProject() }));
  return h('section', { class: 'today-section', 'data-section': 'projects' }, heading('Active projects', more), body);
}

function results(s: Extract<Section, { id: 'results' }>, resultLine: (row: ActivityRow) => TodayActivityResult | null): HTMLElement {
  const body = s.rows.length
    ? h(
        'div',
        { class: 'today-rows' },
        s.rows.map((row) => activityLine(row, resultLine(row)))
      )
    : teach('An agent works for you on a schedule, such as a news summary every morning. Its results show here.', button({ variant: 'secondary', size: 'sm', icon: 'plus', label: 'New agent', onClick: () => void newAgent() }));
  return h('section', { class: 'today-section', 'data-section': 'results' }, heading('Recent results'), body);
}

/** A fresh profile: the three first steps, then the everyday suggestions. */
function start(s: Extract<Section, { id: 'start' }>, fill: Fill): HTMLElement {
  return h(
    'section',
    { class: 'today-section start', 'data-section': 'start' },
    heading('Get started'),
    h(
      'div',
      { class: 'today-rows' },
      teach('Keep related chats, files and decisions together in a project.', button({ variant: 'secondary', size: 'sm', icon: 'plus', label: 'New project', onClick: () => void newProject() })),
      teach('An agent works for you on a schedule, such as a news summary every morning.', button({ variant: 'secondary', size: 'sm', icon: 'plus', label: 'New agent', onClick: () => void newAgent() })),
      teach('Ask for a reminder and it shows here on the day.', button({ variant: 'secondary', size: 'sm', label: 'Try it', onClick: () => fill(REMINDER_EXAMPLE) }))
    ),
    h(
      'div',
      { class: 'suggestions' },
      s.suggestions.map((sug) => h('button', { class: 'suggestion', on: { click: () => fill(sug.text) } }, icon(sug.icon, 17), sug.text))
    )
  );
}

function resultRowByKey(root: ParentNode, identityKey: string): HTMLElement | null {
  const matches = [...root.querySelectorAll<HTMLElement>('[data-today-result-row]')].filter((row) => row.dataset.todayResultRow === identityKey);
  // Contradictory duplicate identities must never make focus choose an arbitrary row.
  return matches.length === 1 ? matches[0]! : null;
}

function resultButtons(row: HTMLElement): HTMLButtonElement[] {
  return [...row.querySelectorAll<HTMLButtonElement>('button[data-result-key]')];
}

function focusResult(row: HTMLElement, identityKey: string, requested: string): boolean {
  const buttons = resultButtons(row);
  const available = ['row', ...buttons.map((button) => button.dataset.resultKey!).filter(Boolean)];
  const key = todayResultFocusKey(requested, available, todayToggleKeyForIdentityKey(identityKey), todayLessKeyForIdentityKey(identityKey));
  if (!key) return false;
  const target = key === 'row' ? row : buttons.find((button) => button.dataset.resultKey === key);
  if (!target) return false;
  target.focus({ preventScroll: true });
  return true;
}

function resultFocusSnapshot(active: Element | null, root: HTMLElement): TodayResultFocusSnapshot | null {
  if (!(active instanceof HTMLElement) || !root.contains(active)) return null;
  const row = active.closest<HTMLElement>('[data-today-result-row]');
  const identityKey = row?.dataset.todayResultRow;
  if (!row || !identityKey || !root.contains(row)) return null;
  const resultKey = active === row ? 'row' : active.dataset.resultKey;
  return resultKey ? { identityKey, resultKey } : null;
}

function restoreResultFocus(root: HTMLElement, snapshot: TodayResultFocusSnapshot): void {
  const row = resultRowByKey(root, snapshot.identityKey);
  if (row) focusResult(row, snapshot.identityKey, snapshot.resultKey);
}

/** The sections, kept between redraws of the home screen so its reads are not repeated. */
export class TodayPanel {
  private days: ActivityDays | null = null;
  private disposed = false;
  readonly el = h('div', { class: 'today', 'aria-label': 'Today' });
  private planned: PlannedRun[] | null = null;
  private calendar: TodayCalendar | null = null;
  private tomorrow: PlannedRun[] | null = null;
  private tasks: TasksOverview | null = null;
  /** The task lists' changes the overview was read at. */
  private tasksFor: string | null = null;
  /** What the reads were made for: the day and the scheduled tasks as they were. */
  private readFor: { day: string; tasks: unknown } | null = null;
  /** The chats with a live turn at the last redraw: a turn that ends may have scheduled a task. */
  private liveKey = '';

  /** The exact history object owns this panel's expansion and return target. */
  private entry: typeof state.view = state.view;
  private renderedVisit = state.visit;
  private visitState: TodayResultsVisitState = todayResultVisits.get(this.entry);
  private expandedRow: ActivityRow | null = null;
  private expandedRowAmbiguous = false;
  private resultReads = new TodayResultReadTracker();
  private resultReadKey = '';
  private resultEntry: object | null = null;
  private resultVisit = -1;
  private resultStatus: 'idle' | 'loading' | 'ready' | 'unavailable' = 'idle';
  private resultViews: RoutineOutputView[] = [];
  private returnFocus: TodayResultReturnTarget | null = null;
  private returnFocusTimer: ReturnType<typeof setTimeout> | null = null;
  private returnFocusListening = false;
  private readonly returnFocusListener = () => this.cancelReturnFocus(true);

  constructor(private fill: Fill) {
    this.returnFocus = this.savedReturnFocus();
    this.update();
    this.armReturnFocus();
  }

  dispose() {
    this.saveVisit();
    this.disposed = true;
    this.cancelReturnFocus(false);
    this.resetResultRead();
    this.dropDays();
  }

  private dropDays() {
    this.days?.dispose();
    this.days = null;
  }

  private saveVisit() {
    todayResultVisits.set(this.entry, this.visitState);
  }

  private savedReturnFocus(): TodayResultReturnTarget | null {
    const target = this.visitState.returnTarget;
    if (!target || !this.visitState.expanded || !sameTodayRoutineIdentity(this.visitState.expanded, target.identity)) return null;
    return { identity: { ...target.identity }, resultKey: target.resultKey };
  }

  /** Load a different home history entry without reusing the previous entry's selection. */
  private changeEntry(): boolean {
    if (this.entry === state.view) return false;
    this.saveVisit();
    this.cancelReturnFocus(false);
    this.resetResultRead();
    this.entry = state.view;
    this.visitState = todayResultVisits.get(this.entry);
    this.returnFocus = this.savedReturnFocus();
    this.armReturnFocus();
    return true;
  }

  private resetResultRead() {
    this.resultReads.cancel();
    this.resultReadKey = '';
    this.resultEntry = null;
    this.resultVisit = -1;
    this.resultStatus = 'idle';
    this.resultViews = [];
  }

  private armReturnFocus() {
    if (!this.returnFocus || this.returnFocusListening || this.disposed) return;
    document.addEventListener('keydown', this.returnFocusListener, true);
    document.addEventListener('pointerdown', this.returnFocusListener, true);
    this.returnFocusListening = true;
  }

  private disarmReturnFocus() {
    if (!this.returnFocusListening) return;
    document.removeEventListener('keydown', this.returnFocusListener, true);
    document.removeEventListener('pointerdown', this.returnFocusListener, true);
    this.returnFocusListening = false;
  }

  private clearReturnFocusTimer() {
    if (this.returnFocusTimer === null) return;
    clearTimeout(this.returnFocusTimer);
    this.returnFocusTimer = null;
  }

  /** A real key/pointer interaction cancels pending focus recovery, including its saved target. */
  private cancelReturnFocus(clearSaved: boolean) {
    this.returnFocus = null;
    this.clearReturnFocusTimer();
    this.disarmReturnFocus();
    if (clearSaved && this.visitState.returnTarget) {
      this.visitState = clearTodayResultReturn(this.visitState);
      this.saveVisit();
    }
  }

  private noteResultActivation(identity: RecordedIdentity, resultKey: string) {
    if (!this.currentPanel()) return;
    this.cancelReturnFocus(false);
    this.visitState = activateTodayResult(this.visitState, identity, resultKey);
    this.saveVisit();
  }

  private toggleResult(identity: RecordedIdentity) {
    if (!this.currentPanel()) return;
    this.cancelReturnFocus(false);
    this.visitState = sameTodayRoutineIdentity(this.visitState.expanded, identity) ? collapseTodayResults() : expandTodayResults(this.visitState, identity);
    this.saveVisit();
    this.resetResultRead();
    this.update();
  }

  private currentPanel(): boolean {
    return !this.disposed && this.entry === state.view && this.renderedVisit === state.visit;
  }

  private retryResult(identity: RecordedIdentity) {
    if (!this.currentPanel() || !sameTodayRoutineIdentity(this.visitState.expanded, identity)) return;
    this.cancelReturnFocus(false);
    this.visitState = clearTodayResultReturn(this.visitState);
    this.saveVisit();
    this.resetResultRead();
    this.update();
  }

  private openResult(identity: RecordedIdentity, view: RoutineOutputView) {
    if (!this.currentPanel() || !sameTodayRoutineIdentity(this.visitState.expanded, identity)) return;
    this.noteResultActivation(identity, routineOutputKey(view.output));
    const sourceVisit = state.visit;
    const unavailable = () => {
      // A late failure must not toast into a later visit, even if it is the same chat.
      if (state.visit === sourceVisit) toast('This result is no longer available.', 'error');
    };
    void openRecordedTarget(
      {
        ...identity,
        artifactId: view.output.artifactId,
        versionId: view.output.versionId,
        report: view.output.report,
      },
      sourceVisit
    ).then((opened) => {
      if (!opened) unavailable();
    }, unavailable);
  }

  private confidential(row: ActivityRow): boolean {
    const conversation = row.conversationId ? state.conversations.find((c) => c.id === row.conversationId) : undefined;
    // An unknown, untitled conversation is not safe to summarize; fail closed.
    return Boolean(conversation?.confidential) || (row.title === null && !conversation);
  }

  private collapsedResult(identity: RecordedIdentity): HTMLElement {
    return recordedOutputStrip([], {
      onOpen: () => undefined,
      onToggle: () => this.toggleResult(identity),
      toggleWhenCollapsed: true,
      toggleKey: todayToggleKey(identity),
      moreLabel: 'More results',
    });
  }

  private loadingResult(identity: RecordedIdentity): HTMLElement {
    return h(
      'div',
      { class: 'today-result-loading' },
      h('span', { class: 'today-detail', role: 'status' }, 'Loading results…'),
      recordedOutputStrip([], {
        onOpen: () => undefined,
        expanded: true,
        onToggle: () => this.toggleResult(identity),
        toggleKey: todayToggleKey(identity),
        lessLabel: 'Less',
      })
    );
  }

  private loadedResult(identity: RecordedIdentity): HTMLElement {
    return recordedOutputStrip(this.resultViews, {
      onOpen: (view) => this.openResult(identity, view),
      expanded: true,
      onToggle: () => this.toggleResult(identity),
      toggleKey: todayToggleKey(identity),
      lessLabel: 'Less',
    });
  }

  private unavailableResult(identity: RecordedIdentity, retry = true): HTMLElement {
    const strip = recordedOutputStrip([], {
      onOpen: () => undefined,
      expanded: true,
      onToggle: retry ? () => this.retryResult(identity) : undefined,
      toggleKey: todayToggleKey(identity),
      lessLabel: 'Try again',
    });
    const less = h(
      'button',
      {
        class: 'run-output more',
        'data-result-key': todayLessKey(identity),
        on: {
          click: (event: MouseEvent) => {
            event.stopPropagation();
            this.toggleResult(identity);
          },
        },
      },
      'Less'
    );
    strip.append(less);
    return h('div', { class: 'today-result-unavailable' }, h('span', { class: 'today-detail', role: 'status' }, 'This result is no longer available.'), strip);
  }

  private resultLine(row: ActivityRow): TodayActivityResult | null {
    const identity = todayRoutineIdentity(row);
    if (!identity) return null;
    const key = todayRoutineIdentityKey(identity);
    const expanded = sameTodayRoutineIdentity(this.visitState.expanded, identity);
    const currentRead = this.resultEntry === this.entry && this.resultVisit === state.visit && this.resultReadKey === key;
    const unavailable = this.expandedRowAmbiguous || this.confidential(row);
    let controls: HTMLElement;
    if (!expanded) controls = this.collapsedResult(identity);
    else if (unavailable || (currentRead && this.resultStatus === 'unavailable')) controls = this.unavailableResult(identity, !unavailable);
    else if (currentRead && this.resultStatus === 'ready') controls = this.loadedResult(identity);
    else controls = this.loadingResult(identity);
    return { identity, controls, onActivate: (resultKey) => this.noteResultActivation(identity, resultKey) };
  }

  /** Start at most one metadata read for the expanded invocation; never prefetch on load. */
  private prepareResults(sections: readonly Section[]) {
    const resultSection = sections.find((section): section is Extract<Section, { id: 'results' }> => section.id === 'results');
    const identity = this.visitState.expanded;
    if (!identity) {
      this.expandedRow = null;
      this.expandedRowAmbiguous = false;
      this.resetResultRead();
      return;
    }
    const rows = resultSection?.rows ?? [];
    const row = findTodayRoutineRow(rows, identity);
    const ambiguous = !row && rows.filter((candidate) => sameTodayRoutineIdentity(todayRoutineIdentity(candidate), identity)).length > 1;
    this.expandedRow = row;
    this.expandedRowAmbiguous = ambiguous;
    const key = todayRoutineIdentityKey(identity);
    const currentRead = this.resultEntry === this.entry && this.resultVisit === state.visit && this.resultReadKey === key;
    if (!row) {
      if (ambiguous && currentRead && this.resultStatus === 'unavailable') return;
      this.resetResultRead();
      if (ambiguous) {
        // Contradictory copies are unavailable, not a reason to choose one or spin forever.
        this.resultReadKey = key;
        this.resultEntry = this.entry;
        this.resultVisit = state.visit;
        this.resultStatus = 'unavailable';
      }
      return;
    }
    if (this.confidential(row)) {
      if (currentRead && this.resultStatus === 'unavailable') return;
      this.resetResultRead();
      this.resultReadKey = key;
      this.resultEntry = this.entry;
      this.resultVisit = state.visit;
      this.resultStatus = 'unavailable';
      return;
    }
    if (currentRead && this.resultStatus !== 'idle') return;
    this.resetResultRead();
    this.startResultRead(identity);
  }

  private isCurrentResultRead(token: TodayResultReadToken, identity: RecordedIdentity, entry: typeof state.view, visit: number): boolean {
    return (
      !this.disposed &&
      this.entry === entry &&
      state.view === entry &&
      state.visit === visit &&
      this.resultEntry === entry &&
      this.resultVisit === visit &&
      this.resultReadKey === todayRoutineIdentityKey(identity) &&
      sameTodayRoutineIdentity(this.visitState.expanded, identity) &&
      this.resultReads.isCurrent(token, identity, visit)
    );
  }

  private startResultRead(identity: RecordedIdentity) {
    const entry = this.entry;
    const visit = state.visit;
    this.resultReadKey = todayRoutineIdentityKey(identity);
    this.resultEntry = entry;
    this.resultVisit = visit;
    this.resultStatus = 'loading';
    this.resultViews = [];
    const token = this.resultReads.begin(identity, visit);
    const finish = (views: RoutineOutputView[] | null) => {
      if (!this.isCurrentResultRead(token, identity, entry, visit)) return;
      this.resultReads.finish(token);
      if (!this.expandedRow || !sameTodayRoutineIdentity(todayRoutineIdentity(this.expandedRow), identity)) {
        this.resetResultRead();
        return;
      }
      if (this.confidential(this.expandedRow)) {
        this.resultViews = [];
        this.resultStatus = 'unavailable';
      } else {
        this.resultViews = views ?? [];
        this.resultStatus = views ? 'ready' : 'unavailable';
      }
      this.update();
    };
    void readRecordedOutputs(identity).then(
      (outputs) => finish(todayRecordedOutputViews(outputs)),
      () => finish(null)
    );
  }

  private scheduleReturnFocus() {
    if (!this.returnFocus || this.disposed) return;
    this.armReturnFocus();
    if (this.returnFocusTimer !== null) return;
    // HomeView focuses the composer in its own task after constructing this panel.
    // Restore after that task too, unless the person has already moved focus.
    this.returnFocusTimer = setTimeout(() => {
      this.returnFocusTimer = setTimeout(() => {
        this.returnFocusTimer = null;
        this.restoreReturnFocus();
      }, 0);
    }, 0);
  }

  private restoreReturnFocus() {
    const target = this.returnFocus;
    if (!target || this.disposed || this.entry !== state.view || this.renderedVisit !== state.visit) return;
    if (!sameTodayRoutineIdentity(this.visitState.expanded, target.identity)) {
      this.returnFocus = null;
      this.disarmReturnFocus();
      return;
    }
    const identityKey = todayRoutineIdentityKey(target.identity);
    const row = resultRowByKey(this.el, identityKey);
    if (!row) {
      this.returnFocus = null;
      this.disarmReturnFocus();
      return;
    }
    if (!this.el.isConnected) {
      // The constructor runs before HomeView attaches it. If it is still detached after
      // those tasks, wait for a later redraw rather than polling a disconnected panel forever.
      return;
    }
    const requestedAvailable = resultButtons(row).some((button) => button.dataset.resultKey === target.resultKey);
    const disclosure = target.resultKey === todayToggleKey(target.identity) || target.resultKey === todayLessKey(target.identity);
    // An output can appear only after its read; an action or disclosure is already focusable.
    if (
      target.resultKey !== 'row' &&
      !requestedAvailable &&
      !disclosure &&
      (this.resultEntry !== this.entry || this.resultVisit !== state.visit || this.resultReadKey !== identityKey || this.resultStatus === 'idle' || this.resultStatus === 'loading')
    )
      return;
    if (focusResult(row, identityKey, target.resultKey)) {
      this.returnFocus = null;
      this.disarmReturnFocus();
    }
  }

  update() {
    if (this.disposed) return;
    const entryChanged = this.changeEntry();
    const visitChanged = !entryChanged && this.renderedVisit !== state.visit;
    this.renderedVisit = state.visit;
    if (visitChanged) {
      this.saveVisit();
      this.cancelReturnFocus(false);
      this.resetResultRead();
      this.visitState = todayResultVisits.get(this.entry);
      this.returnFocus = this.savedReturnFocus();
      this.armReturnFocus();
    }
    this.maybeRead();
    this.maybeReadTasks();
    const sections = todaySections(
      {
        activity: activityInput(),
        projects: state.projects,
        planned: this.planned,
        calendar: this.calendar,
        tomorrow: this.tomorrow,
        tasks: this.tasks,
        advanced: showAdvanced.get(),
        shown: { today: homeShowsToday.get(), projects: homeShowsProjects.get(), results: homeShowsResults.get(), tomorrow: homeShowsTomorrow.get(), days: homeShowsDays.get() },
        place: workPlace.get(),
      },
      Date.now()
    );
    this.prepareResults(sections);
    if (!sections.some((s) => s.id === 'days')) this.dropDays();
    const focused = document.activeElement;
    const restoreDays = !entryChanged && !visitChanged && focused instanceof HTMLElement && this.days?.el.contains(focused);
    const resultFocus = entryChanged || visitChanged ? null : resultFocusSnapshot(focused, this.el);
    if (resultFocus) this.cancelReturnFocus(false);
    clear(
      this.el,
      sections.map((s) => {
        switch (s.id) {
          case 'needsYou':
            return needsYou(s);
          case 'working':
            return working(s);
          case 'today':
            return today(s, this.fill, () => void this.refreshCalendar());
          case 'projects':
            return projects(s);
          case 'tomorrow':
            return tomorrow(s);
          case 'results':
            return results(s, (row) => this.resultLine(row));
          case 'days':
            this.days ??= new ActivityDays(null);
            this.days.update();
            return this.days.el;
          case 'start':
            return start(s, this.fill);
        }
      })
    );
    if (restoreDays && focused instanceof HTMLElement) focused.focus({ preventScroll: true });
    if (resultFocus) restoreResultFocus(this.el, resultFocus);
    this.scheduleReturnFocus();
  }

  /** Reads again on a new day, or when the scheduled tasks changed (a new reminder, a run). */
  private maybeRead() {
    const live = [...state.live.keys()].sort().join();
    if (live !== this.liveKey) {
      this.liveKey = live;
      this.readFor = null;
    }
    const day = new Date().toDateString();
    if (this.readFor && this.readFor.day === day && this.readFor.tasks === state.scheduledTasks) return;
    this.readFor = { day, tasks: state.scheduledTasks };
    void readToday((command, args) => invoke(command, args), new Date()).then((r) => {
      this.planned = r.planned;
      this.calendar = r.calendar;
      this.tomorrow = r.tomorrow;
      // The assistant's `schedule_task` sends no event: a run of a task the window has not
      // heard of means the list is behind, so read it again (once: then it knows the task).
      const known = new Set(state.scheduledTasks.map((t) => t.id));
      if ([...r.planned, ...r.tomorrow].some((run) => !known.has(run.taskId))) void loadScheduled();
      this.update();
    });
  }

  /** Reads the task lists' overview again when a list changed, or a new day began. */
  private maybeReadTasks() {
    const key = `${new Date().toDateString()}|${[...state.tasks].join()}`;
    if (key === this.tasksFor) return;
    this.tasksFor = key;
    void api.tasksOverview().then(
      (overview) => {
        this.tasks = overview;
        this.update();
      },
      () => undefined // Without it the screen still draws, as before tasks existed.
    );
  }

  /** "Read the calendar again": the one network read here, and only on the person's request. */
  private async refreshCalendar() {
    const problems = await call<string[]>('chat_calendar_refresh').catch(() => null);
    if (problems?.length) toast(problems.join('\n'));
    this.readFor = null;
    changed();
  }
}
