/**
 * The Activity list's model (R6.18): what needs the person, what is working, what waits for review
 * and what ended, across agent runs, routine runs and code tasks, built from what the window
 * already holds. Each row carries its state in the shared vocabulary (`core/work-state.ts`), so
 * Activity says what the board and the sidebar say: "Needs you" includes a limit stop,
 * an approval or a question; a finished task with changes is "To review"; a failed run ended
 * "Interrupted" (change `parallel-work-clarity`).
 * Each item is listed once, in one group, with where it runs, its model and one action. A
 * confidential chat's row carries no title and no question (R5.10); no row carries a call's
 * arguments. No DOM here, so the rules are unit-tested; `activity.ts` draws them.
 */
import type { ApprovalRequest } from '../core/api';
import type { Agent, CodeTask, ConversationSummary, LiveRun, RetryReason, RunProblem, StepLeftOut, Task, TaskActivity, TaskRun } from '../core/generated/ipc';
import { plural } from '../core/plural';
import { approvalTitle } from '../chat/approval-title';
import { APP_SCOPE } from '../chat/approval-scope';
import { runModel, runPlace, type RunPlace } from './agent-runs-model';
import { codeTaskState, limitText, RETRY_WHY, taskConversation, UNVERIFIED, type WorkState } from '../core/work-state';

/** What a row stands for. */
export type RowKind = 'approval' | 'paused' | 'choice' | 'question' | 'limit' | 'unverified' | 'failed' | 'review' | 'running' | 'queued' | 'finished';

/** Each row kind's state in the shared vocabulary. */
export const ROW_STATE: Record<RowKind, WorkState> = {
  approval: 'needsYou',
  paused: 'needsYou',
  choice: 'needsYou',
  question: 'needsYou',
  limit: 'needsYou',
  unverified: 'needsYou',
  failed: 'interrupted',
  review: 'toReview',
  running: 'working',
  queued: 'queued',
  finished: 'done',
};

/**
 * What it is: a plain chat (only its approvals are listed), an agent's run, a scheduled run or a
 * code task; or a run started outside the window (R6.25): in a terminal, or by another tool.
 */
export type RowSource = 'chat' | 'agent' | 'scheduled' | 'code' | 'terminal' | 'external';

/** What an outside run's row adds to its state: it went silent, it was stopped, or its process went away. */
export type RowNote = 'noSignal' | 'stopped' | 'interrupted';

/** Where it runs. */
export type RowPlace = RunPlace;

/** The row's one action. */
export type RowAction = 'open' | 'choose' | 'approve' | 'review' | 'report' | 'pr';

export interface ActivityRow {
  /** Unique within the list, for redraws. */
  key: string;
  kind: RowKind;
  source: RowSource;
  /** The agent's, task's or code task's name; `null` for a confidential chat. */
  title: string | null;
  /** The approval's question, a limit explanation, or `null`. */
  detail: string | null;
  place: RowPlace;
  /** `vendor/model`, when known. */
  model: string | null;
  action: RowAction;
  /** When it asked (Needs you), started (Working) or ended (Done), in milliseconds. */
  at: number;
  conversationId: string | null;
  requestId: string | null;
  /** The scheduled task. */
  taskId: string | null;
  codeTaskId: string | null;
  agentId: string | null;
  prUrl: string | null;
  /** Why a scheduled run failed, when it did (U2-09). */
  problem: RunProblem | null;
  /** The live-run registry's run, for a run started outside the window (R6.25). */
  runId: string | null;
  /** The durable routine invocation, from the matching TaskRun; distinct from a live run. */
  routineRunId?: string | null;
  note: RowNote | null;
}

export interface ActivityGroups {
  /** Waiting for an approval, an answer or a decision after a limit. */
  needsYou: ActivityRow[];
  /** Working, and queued to start. */
  working: ActivityRow[];
  /** Code tasks that finished with changes, or whose pull request is open. */
  toReview: ActivityRow[];
  /** Done within the window. */
  done: ActivityRow[];
  /** Done before the window: "Show more". */
  older: ActivityRow[];
}

/** What the list is built from. */
export interface ActivityInput {
  approvals: readonly ApprovalRequest[];
  /** Live turns by conversation: when each started, and whether it ended in an error or waits on a question. */
  live: ReadonlyMap<string, { startedAt: number; error: string | null; question: unknown; ended?: boolean; retry?: { reason: RetryReason } | null }>;
  conversations: readonly ConversationSummary[];
  agents: readonly Agent[];
  tasks: readonly Task[];
  /** Each code task with its status (`code-status.ts → activityOf`). */
  codeTasks: readonly { task: CodeTask; activity: TaskActivity }[];
  /** "Approve simple steps from the Activity list" (default on). */
  approveInline: boolean;
  /** Runs started outside the window, from the live-run registry (none when hidden by the setting). */
  liveRuns?: readonly LiveRun[];
  approveOutside?: boolean;
}

/** An outside run silent for longer says "No signal" (its heartbeat comes every 5 s). */
export const NO_SIGNAL_MS = 20_000;

/** The words of a routine's link to its last run. */
export function lastRunLabel(task: Task): string {
  if (task.lastStatus === 'failed') return 'Last run failed';
  if (task.lastStatus === 'timed_out') return 'Nobody answered in time';
  if (task.lastStatus === 'running') return 'Running…';
  return task.runs?.[task.runs.length - 1]?.firstProblem ? 'Failed first, finished later' : 'Last result';
}

/**
 * What a routine did not do because nobody could approve it, and what the person can do. The run
 * report says the same (`scheduled_runs::StepLeftOut`).
 */
const LEFT_OUT: Record<StepLeftOut, string> = {
  publish: 'It did not publish your work: a routine may not do that by itself. Choose “Pause and notify me” in the routine to approve it while it runs.',
  pay: 'It did not pay or buy anything: a routine may not do that by itself. Choose “Pause and notify me” in the routine to approve it while it runs.',
  websitePayment: 'It stopped before a payment on a website. Do that step yourself.',
  send: 'It did not send something or act on a website: you chose to be asked every time. Choose “Pause and notify me” in the routine to approve it while it runs.',
  sendNotAllowed: 'It did not send something: this routine may not do that by itself. Turn on “Send messages and act on websites” in the routine to let it.',
  service: 'It did not change a connected service: a routine may not do that by itself. Choose “Pause and notify me” in the routine to approve it while it runs.',
  delete: 'It did not delete something: a routine may not do that by itself. Choose “Pause and notify me” in the routine to approve it while it runs.',
  pageNotSaved: 'It did not open a page that its instructions name, because you have not saved them yourself. Open the routine, check its instructions and save it.',
  afterReading: 'It did not do a step that asks first once the run has read outside content. Choose “Pause and notify me” in the routine to approve it while it runs.',
  fileAfterReading:
    'It did not change a file, because it had read pages or messages and nobody was there to approve it. If it saved the text as a document in Cortex, its answer says which. Choose “Pause and notify me” in the routine to approve it while it runs.',
  protected: 'It did not do a step that always asks first. Choose “Pause and notify me” in the routine to approve it while it runs.',
  website: 'It did not act on a website: this routine may not do that by itself. Turn on “Send messages and act on websites” in the routine to let it.',
  isolation: 'It did not run a command on this computer without isolation: a routine may not do that by itself. Choose “Pause and notify me” in the routine to approve it while it runs.',
  changes: 'It did not change files or run a command: this routine may not make changes. Turn on “Allow changes” in the routine to let it.',
  askFirst: 'It did not use a tool that its agent asks about first. Choose “Pause and notify me” in the routine to approve it while it runs.',
  unclear: 'It did not use a tool, because Cortex cannot tell what it does. Choose “Pause and notify me” in the routine to approve it while it runs.',
};

/** Why a run failed, as one sentence for its row (U2-09); the run report says the same. */
export function problemText(problem: RunProblem): string {
  switch (problem.kind) {
    case 'missingConnection':
      return { email: 'Email needs connecting', calendar: 'Calendar needs connecting', files: 'Files need connecting', web: 'Web needs connecting' }[problem.connection];
    case 'unverified':
      return UNVERIFIED[problem.reason];
    case 'leftOut':
      return LEFT_OUT[problem.step];
    case 'noAnswer':
      return 'Failed: it ended without an answer.';
    case 'timedOut':
      return 'Failed: nobody approved its step in time.';
    case 'noModel':
      return 'Failed: there was no model to run it on.';
    case 'notStarted':
      return 'Failed: it could not start. Try running it again.';
    case 'interrupted':
      return 'Failed: the app closed while it ran.';
    case 'stepsFailed':
      return plural(problem.count, { one: 'Failed: a step could not run, and the run did not do it another way.', other: 'Failed: {0} steps could not run, and the run did not do them another way.' });
  }
}

/** How far back Done reaches before "Show more": 7 days. */
export const DONE_WINDOW_MS = 7 * 86_400_000;

/** Whether an approval may be answered from its row: not irreversible, no risk reason, no untrusted content, not confidential. */
export function simpleApproval(request: ApprovalRequest, confidential: boolean): boolean {
  return !confidential && request.irreversible === false && !request.untrusted && !request.reason;
}

const time = (at: string | null | undefined): number => (at ? Date.parse(at) || 0 : 0);

/** Include a durable routine identity in a row key without changing legacy keys. */
function routineKey(key: string, routineRunId: string | null | undefined): string {
  return routineRunId ? `${key}:routine:${routineRunId}` : key;
}

/** Builds the three groups at `now`. */
export function activityList(input: ActivityInput, now: number, window = DONE_WINDOW_MS): ActivityGroups {
  const ctx = new Context(input);
  const needsYou = ctx.needsYou();
  const outside = outsideRows(ctx.outsideRuns(), now);
  const toReview = ctx.toReview();
  const working = ctx.working();
  for (const row of outside.working) {
    if (row.kind === 'approval' && input.approveOutside !== false) needsYou.push(row);
    else working.push(row);
  }
  const finished = [...ctx.interrupted(), ...ctx.done(), ...outside.done].sort((a, b) => b.at - a.at);
  return {
    needsYou,
    working: working.sort((a, b) => a.at - b.at),
    toReview: toReview.sort((a, b) => b.at - a.at),
    done: finished.filter((r) => now - r.at <= window),
    older: finished.filter((r) => now - r.at > window),
  };
}

/** Count the same decisions as Needs you, including limit stops and outside approvals. */
export function needsYouCount(input: ActivityInput): number {
  const outside = input.approveOutside === false ? 0 : (input.liveRuns ?? []).filter((run) => outsideCard(run)).length;
  return new Context(input).needsYou().length + outside;
}

/** The working state of one build: lookups, and the conversations already listed. */
class Context {
  private listed = new Set<string>();
  private chats: Map<string, ConversationSummary>;
  private agents: Map<string, Agent>;
  private tasks: Map<string, Task>;
  private paused = new Map<string, NonNullable<Task['needsYou']>>();
  private runs = new Map<Task, Map<string, TaskRun>>();
  /** Code tasks by any of their chats. */
  private codeByChat = new Map<string, CodeTask>();
  private codeListed = new Set<string>();
  /** Recorder IDs by conversation, only for limit rows actually shown in Needs you. */
  private limitRuns = new Map<string, string>();
  /** Scheduled tasks with a row already: a paused run is not also "running". */
  private tasksListed = new Set<string>();

  constructor(private input: ActivityInput) {
    this.chats = new Map(input.conversations.map((c) => [c.id, c]));
    this.agents = new Map(input.agents.map((a) => [a.id, a]));
    this.tasks = new Map(input.tasks.map((t) => [t.id, t]));
    for (const { needsYou } of input.tasks) if (needsYou) this.paused.set(needsYou.requestId, needsYou);
    for (const { task } of input.codeTasks) for (const id of task.conversations) this.codeByChat.set(id, task);
  }

  private agent(id: string | null | undefined): Agent | undefined {
    return id ? this.agents.get(id) : undefined;
  }

  private task(id: string | null | undefined): Task | undefined {
    return id ? this.tasks.get(id) : undefined;
  }

  private runEnd(task: Task, id: string) {
    let runs = this.runs.get(task);
    if (!runs) {
      runs = new Map<string, TaskRun>();
      // Several failures before chat creation can share the empty ID. Keep the first.
      for (const run of task.runs ?? []) if (!runs.has(run.conversationId)) runs.set(run.conversationId, run);
      this.runs.set(task, runs);
    }
    return runs.get(id);
  }

  /** A row for conversation `id`, with what it is, its name, place and model filled in. */
  private row(kind: RowKind, action: RowAction, at: number, id: string | null, over: Partial<ActivityRow> = {}): ActivityRow {
    const chat = id ? this.chats.get(id) : undefined;
    const code = id ? this.codeByChat.get(id) : undefined;
    // A run that never had a chat still belongs to its task (R6.23).
    const task = this.task(chat?.taskId ?? over.taskId);
    const agent = this.agent(chat?.agentId ?? task?.agentId);
    const source: RowSource = code ? 'code' : task ? 'scheduled' : agent ? 'agent' : 'chat';
    const confidential = chat?.confidential || code?.conversations.some((chatId) => this.chats.get(chatId)?.confidential);
    const title = confidential ? null : (code?.title ?? task?.title ?? agent?.name ?? chat?.title ?? null);
    return {
      key: routineKey(`${kind}:${over.requestId ?? id ?? over.codeTaskId ?? over.taskId ?? ''}`, over.routineRunId),
      kind,
      source,
      title,
      detail: null,
      place: runPlace(code != null, agent),
      model: runModel(chat, task, agent),
      action,
      at,
      conversationId: id,
      requestId: null,
      taskId: task?.id ?? null,
      codeTaskId: code?.id ?? null,
      agentId: agent?.id ?? null,
      prUrl: null,
      problem: null,
      runId: null,
      routineRunId: null,
      note: null,
      ...over,
    };
  }

  private mark(id: string | null, taskId: string | null = null) {
    const task = taskId ?? (id ? this.chats.get(id)?.taskId : null);
    if (task) this.tasksListed.add(task);
    if (!id) return;
    this.listed.add(id);
    const code = this.codeByChat.get(id);
    if (code) this.codeListed.add(code.id);
  }

  needsYou(): ActivityRow[] {
    const rows: ActivityRow[] = [];
    const requests = new Set<string>();
    for (const r of this.input.approvals) {
      if (r.conversation_id?.startsWith(APP_SCOPE)) continue;
      const chat = r.conversation_id ? this.chats.get(r.conversation_id) : undefined;
      const confidential = Boolean(chat?.confidential);
      const agent = this.agent(chat?.agentId);
      const paused = this.paused.get(r.request_id);
      const action: RowAction = this.input.approveInline && simpleApproval(r, confidential) ? 'approve' : 'review';
      const detail = confidential ? null : approvalTitle(r, agent ? { name: agent.name, machine: Boolean(agent.machine) } : null);
      rows.push(this.row('approval', action, time(paused?.since) || 0, r.conversation_id, { requestId: r.request_id, detail, key: `approval:${r.request_id}` }));
      requests.add(r.request_id);
      this.mark(r.conversation_id, paused?.taskId ?? null);
    }
    for (const t of this.input.tasks) {
      const p = t.needsYou;
      if (!p || requests.has(p.requestId)) continue;
      rows.push(this.row('paused', 'review', time(p.since), p.conversationId, { requestId: p.requestId, taskId: t.id, title: this.chats.get(p.conversationId)?.confidential ? null : t.title }));
      this.mark(p.conversationId, t.id);
    }
    // A routine that sent by itself, until its person says whether it still may. Its run may work,
    // or wait with a card, at the same time.
    for (const t of this.input.tasks) if (t.needsChoice) rows.push(this.row('choice', 'choose', 0, null, { taskId: t.id, detail: 'It used to send messages or act on websites by itself. Choose whether it still may.' }));
    for (const [id, turn] of this.input.live) {
      if (this.listed.has(id) || turn.ended || !turn.question || id.startsWith(APP_SCOPE)) continue;
      rows.push(this.row('question', 'open', turn.startedAt, id));
      this.mark(id);
    }
    // A code task whose status says it waits, when its card is not in this window's list.
    for (const { task, activity } of this.input.codeTasks) {
      if (this.codeListed.has(task.id) || activity.kind !== 'needsYou' || activity.reason === 'failed') continue;
      const chat = taskConversation(task, activity);
      const last = task.lastRun;
      const detail = activity.reason === 'limit' ? limitText(last?.limit) : null;
      if (activity.reason === 'limit' && last?.limit && last.runId && chat && chat === last.conversationId) this.limitRuns.set(chat, last.runId);
      const reason = activity.reason === 'unverified' && last?.unverified;
      rows.push(this.row(activity.reason, 'open', 0, chat, { codeTaskId: task.id, key: `code:${task.id}`, detail, problem: reason ? { kind: 'unverified', reason } : null }));
      this.mark(chat);
      this.codeListed.add(task.id);
    }
    // In the order they asked; approvals the window heard of have no time, and keep theirs.
    return rows;
  }

  /** Whether the row of a listed chat can say how its routine run ended: its task still knows. */
  private remembers(id: string): boolean {
    const chat = this.chats.get(id);
    const task = this.task(chat?.taskId);
    return Boolean(chat && !chat.archived && task && this.runEnd(task, id));
  }

  /** After a restart a window turn can appear here as either a chat or a Code run. */
  outsideRuns(): LiveRun[] {
    const runs: LiveRun[] = [];
    for (const run of this.input.liveRuns ?? []) {
      const id = run.conversationId;
      // After a restart the registry still holds the app's own ended routine runs. The chat's row
      // says how each ended and opens what it made; a second row would hide those results.
      if (run.origin === 'routine' && id && (run.interrupted || run.endedAt) && this.remembers(id)) continue;
      if (run.origin === 'app' && id) {
        if ((run.kind === 'chat' || run.kind === 'code') && run.state === 'stopped' && run.id && this.limitRuns.get(id) === run.id) continue;
        if (this.chats.get(id)?.confidential) {
          runs.push({ ...run, title: '' });
          continue;
        }
      }
      runs.push(run);
    }
    return runs;
  }

  /** Code tasks to review: changes from their last run, or an open pull request. */
  toReview(): ActivityRow[] {
    const rows: ActivityRow[] = [];
    for (const { task, activity } of this.input.codeTasks) {
      if (this.codeListed.has(task.id) || codeTaskState(activity, task) !== 'toReview') continue;
      const chat = task.conversations[0] ?? null;
      const pr = activity.kind === 'prOpen' ? task.pr : null;
      rows.push(this.row('review', pr ? 'pr' : 'review', time(task.lastRun?.at) || time(task.pr?.checkedAt), chat, { codeTaskId: task.id, prUrl: pr?.url ?? null, key: `code:${task.id}` }));
      this.mark(chat);
      this.codeListed.add(task.id);
    }
    return rows;
  }

  /** What stopped before finishing: code tasks whose run failed or whose folder is gone, and routine runs that failed and were not opened yet. */
  interrupted(): ActivityRow[] {
    const rows: ActivityRow[] = [];
    for (const { task, activity } of this.input.codeTasks) {
      if (this.codeListed.has(task.id) || codeTaskState(activity, task) !== 'interrupted') continue;
      const chat = task.conversations[0] ?? null;
      rows.push(this.row('failed', 'open', time(task.lastRun?.at) || time(task.updatedAt), chat, { codeTaskId: task.id, key: `code:${task.id}` }));
      this.mark(chat);
      this.codeListed.add(task.id);
    }
    for (const t of this.input.tasks) {
      const id = t.lastConversation;
      if (!id || this.listed.has(id) || (t.lastStatus !== 'failed' && t.lastStatus !== 'timed_out')) continue;
      if (!this.chats.get(id)?.unread || this.input.live.has(id)) continue;
      const end = this.runEnd(t, id);
      const routineRunId = end?.runId ?? null;
      // "Run now" is no run of its schedule, so `lastRun` can be from long before.
      rows.push(this.row('failed', 'open', time(end?.at) || time(t.lastRun) || time(this.chats.get(id)?.updatedAt), id, { problem: end?.problem ?? null, routineRunId }));
      this.mark(id);
    }
    return rows;
  }

  working(): ActivityRow[] {
    const rows: ActivityRow[] = [];
    for (const [id, turn] of this.input.live) {
      if (this.listed.has(id) || turn.ended || turn.error) continue;
      const chat = this.chats.get(id);
      if (!chat || !(chat.agentId || chat.taskId || this.codeByChat.has(id))) continue;
      rows.push(this.row('running', 'open', turn.startedAt, id, { detail: turn.retry ? RETRY_WHY[turn.retry.reason] : null }));
      this.mark(id);
    }
    for (const { task, activity } of this.input.codeTasks) {
      if (this.codeListed.has(task.id) || (activity.kind !== 'running' && activity.kind !== 'queued')) continue;
      const chat = task.conversations[0] ?? null;
      // Started before this window heard of it: no start time to count from.
      rows.push(this.row(activity.kind, 'open', 0, chat, { codeTaskId: task.id, key: `code:${task.id}` }));
      this.mark(chat);
      this.codeListed.add(task.id);
    }
    for (const t of this.input.tasks) {
      const id = t.lastConversation;
      if (t.lastStatus !== 'running' || this.tasksListed.has(t.id) || (id && this.listed.has(id))) continue;
      rows.push(this.row('running', 'open', time(t.lastRun), id, { taskId: t.id, title: t.title, key: `task:${t.id}` }));
      this.mark(id, t.id);
    }
    return rows;
  }

  done(): ActivityRow[] {
    const rows: ActivityRow[] = [];
    for (const { task, activity } of this.input.codeTasks) {
      if (this.codeListed.has(task.id)) continue;
      const pr = task.pr && activity.kind !== 'idle' ? task.pr : null;
      const finished = activity.kind === 'merged' || activity.kind === 'prOpen' || (activity.kind === 'idle' && task.lastRun);
      if (!finished) continue;
      const at = Math.max(time(task.merged?.at), time(task.pr?.checkedAt), time(task.lastRun?.at));
      const chat = task.conversations[0] ?? null;
      rows.push(this.row('finished', pr ? 'pr' : 'open', at, chat, { codeTaskId: task.id, prUrl: pr?.url ?? null, key: `code:${task.id}` }));
      this.mark(chat);
      this.codeListed.add(task.id);
    }
    for (const c of this.input.conversations) {
      if (this.listed.has(c.id) || c.archived || this.input.live.has(c.id) || this.codeByChat.has(c.id)) continue;
      if (!c.agentId && !c.taskId) continue;
      // R6.8 writes a report for the scheduled runs of an agent.
      const task = this.task(c.taskId);
      const report = Boolean(task && (c.agentId ?? task.agentId));
      // A run that failed is listed as failed, with why, never as finished (U2-09).
      const end = task ? this.runEnd(task, c.id) : undefined;
      const failed = end && end.status !== 'ok';
      const routineRunId = end?.runId ?? null;
      // It found another way, and still says which step it did without.
      const leftOut = end?.problem?.kind === 'leftOut';
      rows.push(
        this.row(failed ? 'failed' : 'finished', report ? 'report' : 'open', time(c.updatedAt), c.id, {
          problem: failed || leftOut ? (end?.problem ?? null) : null,
          routineRunId,
          detail: !failed && end?.firstProblem ? 'Failed first, finished later' : null,
        })
      );
      this.mark(c.id);
    }
    // A run that failed before it had a chat (R6.23): its task's own row, which opens the task.
    for (const t of this.input.tasks) {
      if (t.lastConversation || (t.lastStatus !== 'failed' && t.lastStatus !== 'timed_out')) continue;
      const end = this.runEnd(t, '');
      const routineRunId = end?.runId ?? null;
      rows.push(this.row('failed', 'open', time(end?.at) || time(t.lastRun), null, { taskId: t.id, title: t.title, problem: end?.problem ?? null, routineRunId, key: routineKey(`task:${t.id}`, routineRunId) }));
    }
    return rows;
  }
}

/** Where an outside run came from, as the row's source. A routine of another process is a scheduled run. */
const ORIGIN_SOURCE: Record<LiveRun['origin'], RowSource> = { app: 'chat', terminal: 'terminal', routine: 'scheduled', external: 'external' };

export function controllable(run: LiveRun): boolean {
  return run.origin === 'terminal' && run.control && !run.interrupted && (run.state === 'running' || run.state === 'waiting');
}

interface OutsideCard {
  requestId: string;
  action: string;
  reason?: string;
  arguments?: string;
  repeatable: boolean;
}

export function outsideCard(run: LiveRun): OutsideCard | null {
  const card = run.waiting as Partial<OutsideCard> | null;
  if (!controllable(run) || run.state !== 'waiting' || typeof card?.requestId !== 'string' || !/^[a-f0-9]{32}$/.test(card.requestId) || typeof card.action !== 'string') return null;
  return { requestId: card.requestId, action: card.action, reason: typeof card.reason === 'string' ? card.reason : '', arguments: typeof card.arguments === 'string' ? card.arguments : '', repeatable: card.repeatable === true };
}

/** Registry snapshots repeat at each heartbeat and may overlap the initial list request. */
export function newOutsideApprovals(runs: readonly LiveRun[], notified: Set<string>): string[] {
  const fresh: string[] = [];
  for (const run of runs) {
    const card = outsideCard(run);
    if (!card || notified.has(card.requestId)) continue;
    notified.add(card.requestId);
    fresh.push(card.requestId);
  }
  return fresh;
}

/** Outside runs' rows (R6.25): live ones are Working; ended ones are Completed or Interrupted (the registry keeps them a day). */
export function outsideRows(runs: readonly LiveRun[], now: number): { working: ActivityRow[]; done: ActivityRow[] } {
  const working: ActivityRow[] = [];
  const done: ActivityRow[] = [];
  for (const run of runs) {
    const ended = run.interrupted || run.state === 'done' || run.state === 'failed' || run.state === 'stopped';
    const silent = !ended && now - time(run.heartbeatAt) > NO_SIGNAL_MS;
    const note: RowNote | null = run.interrupted ? 'interrupted' : run.state === 'stopped' ? 'stopped' : silent ? 'noSignal' : null;
    const row: ActivityRow = {
      key: `run:${run.id}`,
      // In the shared vocabulary: one that failed, was stopped or lost its process ended Interrupted.
      kind: ended ? (run.state === 'done' && !run.interrupted ? 'finished' : 'failed') : outsideCard(run) ? 'approval' : 'running',
      source: ORIGIN_SOURCE[run.origin],
      title: run.title || null,
      detail: null,
      place: run.workspace?.worktree ? 'worktree' : 'computer',
      model: run.model || null,
      action: 'open',
      at: ended ? time(run.endedAt) || time(run.heartbeatAt) : time(run.startedAt),
      conversationId: null,
      requestId: null,
      taskId: null,
      codeTaskId: null,
      agentId: null,
      prUrl: null,
      problem: run.unverified ? { kind: 'unverified', reason: run.unverified } : null,
      runId: run.id,
      routineRunId: null,
      note,
    };
    (ended ? done : working).push(row);
  }
  return { working, done };
}

/** How many outside runs are working now, for the Activity entry. */
export function outsideWorking(runs: readonly LiveRun[], now: number): number {
  return outsideRows(runs, now).working.length;
}
