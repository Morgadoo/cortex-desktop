/** The page's state, and the live turns Rust streams into it. */
import type { ApprovalMode, ApprovalRequest, ChatEvent, Agent, ConversationSummary, Instructions, UsageTotals, Skill, Model, Part, Project, Speed } from './api';
import { merge, noTopics, type Topic, type Topics } from './change-topics';
import { perfFrame } from './perf';
import { choice, flag, json } from './prefs';
import type { ConnectionGroup } from './connections';
import type { LibraryTab } from './library';
import type { ProjectTab } from './project-page';
import type { ProjectCitation } from './project-citations';
import { pillarOf, type Pillar } from './pillars';
import type { CodeTask, LiveRun, Repo, Task, TaskActivity } from './generated/ipc';

// Knowledge outside a project is one page, the Library, at a tab (`core/library.ts`).
// `activity`: what needs the person, works and is done (`pages/activity.ts`, R6.18).
// `packages`: the code packages of the repositories (`pages/packages.ts`, V1.8).
export type Page = 'connections' | 'scheduled' | 'activity' | 'agents' | 'library' | 'chats' | 'projects' | 'packages' | 'performance';

export type View =
  // `code`: the Code pillar's new session (a folder to work in), not a plain new chat.
  | { kind: 'home'; projectId?: string | null; agentId?: string | null; code?: boolean; activityDay?: string; scope?: string }
  | { kind: 'agent'; id: string }
  | { kind: 'chat'; id: string }
  | { kind: 'compare'; prompt: string; columns: { id: string; model: string }[] }
  // A repository's task board (`pages/repo-board.ts`).
  | { kind: 'board'; repoId: string; taskId?: string; reviewMerge?: boolean }
  // A project's page at one of its tabs (`pages/project-home.ts`, `core/project-page.ts`).
  | { kind: 'project'; id: string; tab?: ProjectTab; citation?: ProjectCitation; activityDay?: string; taskId?: string }
  // A run started outside the window, read-only (`chat/run-view.ts`, R6.25).
  | { kind: 'run'; id: string }
  // `group` is read by Ligações only: the group it opens at (`core/connections.ts`); `tab` and
  // `scope` by the Library only: the tab it opens at and the project it shows (none: everything).
  | { kind: 'page'; page: Page; group?: ConnectionGroup; tab?: LibraryTab; scope?: string };

export interface SubagentStatus {
  title: string;
  status: string;
  activity: string;
}

/** A failed model call about to be made again (the `retrying` event), until it ends. */
export type Retry = Pick<Extract<ChatEvent, { type: 'retrying' }>, 'reason' | 'attempt' | 'attempts' | 'until' | 'since'>;

/** A reply as it streams in, before it is read back from disk. */
export interface LiveTurn {
  parts: Part[];
  /** The tool the model is writing a call to, and the lines of text the call holds so far. */
  pending: string | null;
  /** The lines written so far in that call. */
  written: number;
  question: { callId: string; question: string; options: string[] } | null;
  error: string | null;
  /** With `error`: the models the turn called and gave up on. */
  failedModels?: string[];
  startedAt: number;
  /** The model is summarizing earlier turns to make room. */
  compacting: boolean;
  /** Since when the chat says that it saves a restore point of its folder. */
  savingPoint?: number | undefined;
  /** The model's service did not answer and is asked again. */
  retry: Retry | null;
  /** How often words were taken back: what is drawn of them must go, as parts otherwise only grow. */
  rewound?: number;
  /** When each part began and ended, by index, for step durations. */
  starts: number[];
  ends: number[];
  /** Guidance the user sent while the turn ran, shown where it joined. */
  steers: string[];
  /** The first message of the saved chat that is this turn's own, once its request is saved. */
  from?: number;
  /** This page saw the turn start, so it holds all of it (not only what came after it opened). */
  seenStart?: boolean;
  ended?: boolean;
}

function fresh(): LiveTurn {
  return { parts: [], pending: null, written: 0, question: null, error: null, startedAt: Date.now(), compacting: false, retry: null, starts: [], ends: [], steers: [] };
}

/** Takes back the last `text` and `reasoning` characters, of a call that broke off: the next one starts over. */
function withdraw(turn: LiveTurn, text: number, reasoning: number) {
  const left = { text, reasoning };
  for (;;) {
    const last = turn.parts[turn.parts.length - 1];
    if (last?.kind !== 'text' && last?.kind !== 'reasoning') break;
    const gone = Math.min(left[last.kind], last.text.length);
    if (!gone) break;
    left[last.kind] -= gone;
    last.text = last.text.slice(0, last.text.length - gone);
    if (last.text) break;
    turn.parts.pop();
    turn.starts.length = turn.parts.length;
    turn.ends.length = Math.min(turn.ends.length, turn.parts.length);
  }
  turn.rewound = (turn.rewound ?? 0) + 1;
}

/** Takes a page's code out of the message it was written in: the call that starts now keeps it as an app. */
function takeOut(turn: LiveTurn, page: unknown) {
  if (typeof page !== 'string' || !page) return;
  for (const part of turn.parts) {
    const at = part.kind === 'text' ? part.text.indexOf(page) : -1;
    if (part.kind !== 'text' || at < 0) continue;
    const open = part.text.lastIndexOf('```', at);
    const close = part.text.indexOf('```', at + page.length);
    if (open < 0 || close < 0) continue;
    part.text = `${part.text.slice(0, open).trimEnd()}\n\n${part.text.slice(close + 3).trimStart()}`.trim();
    turn.rewound = (turn.rewound ?? 0) + 1;
  }
}

/** Starts a part, ending the one before it unless it already ended (a tool ends on its result). */
function begin(turn: LiveTurn, part: Part) {
  const now = Date.now();
  const previous = turn.parts.length - 1;
  if (previous >= 0 && turn.parts[previous]?.kind !== 'tool' && turn.ends[previous] === undefined) turn.ends[previous] = now;
  turn.parts.push(part);
  turn.starts.push(now);
}

/** Close every outstanding step, including parallel calls cancelled without a result. */
export function endSteps(turn: LiveTurn) {
  turn.ended = true;
  turn.retry = null;
  const now = Date.now();
  for (const [i, part] of turn.parts.entries()) {
    turn.ends[i] ??= now;
    if (part.kind === 'tool' && part.name === 'show' && part.output === null) {
      part.isError = true;
      part.output = 'Stopped';
    }
  }
}

/** A completed delegate cannot still have a running worker, even with truncated output. */
export function workerStatus(running: boolean, report?: string, progress?: string) {
  if (report === 'done' || report === 'failed') return report;
  if (progress === 'done' || progress === 'failed') return progress;
  return running ? 'running' : 'failed';
}

/**
 * The Code approval mode: the one new chats start with, remembered per
 * device; Auto unless chosen. A chat that has its own (picked in it) keeps it, so asking first in
 * one task does not make the others ask (change `parallel-work-clarity`).
 */
const approvalMode = choice<ApprovalMode>('cortex.mode', ['ask', 'accept_edits', 'plan', 'auto'], 'auto');
const MODES: readonly ApprovalMode[] = ['ask', 'accept_edits', 'plan', 'auto'];
const chatModes = json<Record<string, ApprovalMode>>('cortex.chatModes', () => ({}));

function storedMode(): ApprovalMode {
  return approvalMode.get();
}

/** The Code mode of chat `conversationId`: its own, else the one new chats start with. */
export function modeOf(conversationId: string | null): ApprovalMode {
  const own = conversationId ? chatModes.get()[conversationId] : undefined;
  return own && MODES.includes(own) ? own : storedMode();
}

export const state = {
  view: { kind: 'home' } as View,
  /** Monotonic navigation visit, including Back/Forward: async work cannot revive an old visit. */
  visit: 0,
  /** The pillar whose list the sidebar shows: the one the view belongs to, or the last one (see `show`). */
  pillar: 'chat' as Pillar,
  conversations: [] as ConversationSummary[],
  projects: [] as Project[],
  models: [] as Model[],
  /** Whether the list has arrived once: until then, no models does not mean none is set up. */
  modelsLoaded: false,
  model: null as string | null,
  /** The model new chats start with (`chat_set_default_model`); a chat keeps its own (`core/models.ts → pickModel`). */
  defaultModel: null as string | null,
  speed: 'fast' as Speed,
  // Auto by default: the assistant decides when to ask (remembered per device).
  approval: storedMode(),
  instructions: { tone: '', custom: '', name: '' } as Instructions,
  live: new Map<string, LiveTurn>(),
  /**
   * Chats whose message was sent but whose turn has not started yet. They count as answering
   * (see `replyPending`), so the "no answer" notice is not drawn in the moment before the start.
   */
  awaiting: new Set<string>(),
  approvals: [] as ApprovalRequest[],
  skills: [] as Skill[],
  agents: [] as Agent[],
  /** Sub-agent progress by the `delegate` call that started them. */
  subagents: new Map<string, SubagentStatus[]>(),
  /** When each project's notebook last changed in the background (`notebook` events), by project id. */
  notebooks: new Map<string, number>(),
  /** When each project's decision log last changed (`decisions` events), by project id. */
  decisions: new Map<string, number>(),
  /** When each task list last changed (`tasks` events), by project id; '' is the person's own list. */
  tasks: new Map<string, number>(),
  /** Each conversation's usage when its current or last turn started, to price the reply. */
  usageBeforeTurn: new Map<string, UsageTotals>(),
  /** The latest usage of each conversation, and its model's window. */
  usage: new Map<string, { usage: UsageTotals; window: number }>(),
  sidebarCollapsed: false,
  /** The Code pillar: the folder new sessions work in. */
  workdir: null as string | null,
  /** The Código pillar's repositories and code tasks (`shell/code-list.ts` loads them). */
  repos: [] as Repo[],
  codeTasks: [] as CodeTask[],
  /** Each code task's status, by task id, as the backend last said (`chat://code-task`). */
  taskStatus: new Map<string, TaskActivity>(),
  /** When this window last received each code task's status, by task id: the board's last activity. */
  taskSeen: new Map<string, number>(),
  /** How many code task turns run at once (Settings), for the queue's explanation. */
  taskLimit: 3,
  /** The scheduled tasks, for the Activity list and its badge (`pages/activity.ts → watchActivity`). */
  scheduledTasks: [] as Task[],
  /** Runs started outside the window, from the live-run registry (`chat://live-runs`, R6.25). */
  liveRuns: [] as LiveRun[],
  history: [] as View[],
  future: [] as View[],
};

type Listener = (topics: Topics) => void;
const listeners = new Set<Listener>();

export function subscribe(listener: Listener): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/**
 * Everything listening re-renders on the next frame, once, however many changes came in. A
 * streaming event names its chat (`{ live: id }`) so only that live turn is redrawn; with no
 * topic, everything is.
 */
let pending: Topics | null = null;
export function changed(topic: Topic = 'all') {
  if (pending) {
    merge(pending, topic);
    return;
  }
  pending = merge(noTopics(), topic);
  requestAnimationFrame(() => {
    const topics = pending ?? noTopics();
    pending = null;
    perfFrame(() => {
      for (const listener of listeners) listener(topics);
    });
  });
}

/**
 * A reply is being made in this chat now. An ended turn stays live until its saved reply is drawn:
 * a mark drawn at that moment would stay after a stop, when nothing else redraws it.
 */
export function isWorking(id: string): boolean {
  const live = state.live.get(id);
  return Boolean(live && !live.error && !live.ended);
}

/** A chat's reply is on its way: its turn is live, or its message was sent and the turn is about to start. */
export function replyPending(id: string): boolean {
  return state.live.has(id) || state.awaiting.has(id);
}

/**
 * The change an event makes, for `changed()`. Streamed text, reasoning, steering notes, a tool
 * being written and sub-agent progress touch only that chat's live turn; anything else (a turn
 * starting or ending, a tool's start or result, a question, usage, a title) may change what the
 * sidebar, header or composer show, so it redraws everything. `fresh` is whether the event
 * created the live turn, which changes the running dot in the sidebar.
 */
export function eventTopic(event: ChatEvent, fresh: boolean): Topic {
  if (fresh) return 'all';
  switch (event.type) {
    case 'text':
    case 'reasoning':
    case 'withdrawn':
    case 'steered':
    case 'toolPending':
    case 'subagent':
      return { live: event.conversationId };
    default:
      return 'all';
  }
}

/**
 * Shows `view`, and selects the pillar it belongs to; a view outside the pillars (Library's
 * pages, Ligações) keeps the one in use, so the sidebar's list stays where the user was.
 */
function show(view: View) {
  state.visit += 1;
  state.view = view;
  state.pillar = pillarOf(view, state.conversations) ?? state.pillar;
  changed();
}

/** Navigation precedes the frame that reattaches the shared composer. */
export function composerDestination(attached: string | null): string | null {
  return state.view.kind === 'chat' ? state.view.id : attached;
}

/** Creation returns the task before either the task list or conversation summaries refresh. */
export function openCreatedTask(task: CodeTask) {
  const id = task.conversations[0];
  if (!id) return;
  if (!state.codeTasks.some((t) => t.id === task.id)) state.codeTasks.unshift(task);
  navigate({ kind: 'chat', id });
}

export function navigate(view: View, record = true) {
  // Capture the owner when opening a draft. A later reassignment must not move its contents.
  if (view.kind === 'home' && view.agentId && !view.projectId) {
    const agent = view.agentId;
    const owner = state.projects.find((p) => p.agentIds.includes(agent));
    if (owner) view = { ...view, projectId: owner.id };
  }
  if (record) {
    state.history.push(state.view);
    state.future = [];
  }
  show(view);
}

export function back() {
  const previous = state.history.pop();
  if (!previous) return;
  state.future.push(state.view);
  show(previous);
}

export function forward() {
  const next = state.future.pop();
  if (!next) return;
  state.history.push(state.view);
  show(next);
}

export function currentModel(): Model | undefined {
  return state.models.find((m) => m.reference === state.model);
}

/**
 * Folds one streamed event into the live turn of its conversation. Returns true when the turn
 * ended, so the caller reloads the stored conversation.
 */
export function applyEvent(event: ChatEvent): boolean {
  const id = event.conversationId;
  let live = state.live.get(id);
  const ensure = (): LiveTurn => {
    if (!live) {
      live = fresh();
      state.live.set(id, live);
    }
    return live;
  };
  switch (event.type) {
    case 'submitted':
      if (live) live.from = event.from;
      return false;
    case 'started': {
      const before = state.usage.get(id)?.usage;
      if (before) state.usageBeforeTurn.set(id, before);
      else state.usageBeforeTurn.delete(id);
      state.awaiting.delete(id);
      state.live.set(id, { ...fresh(), seenStart: true });
      return false;
    }
    case 'steered': {
      const turn = ensure();
      turn.steers.push(event.text);
      return false;
    }
    case 'notice':
      // A note after the reply finished (a skill learned from it): the saved chat has it, so
      // reload instead of reopening a live turn.
      if (!live) return true;
      // Keep time indices aligned when a routing notice precedes the first shared thought.
      begin(live, { kind: 'notice', text: event.text });
      return false;
    case 'text': {
      if (!event.text) return false;
      const turn = ensure();
      const last = turn.parts[turn.parts.length - 1];
      if (last?.kind === 'text') last.text += event.text;
      else begin(turn, { kind: 'text', text: event.text });
      turn.pending = null;
      return false;
    }
    case 'reasoning': {
      if (!event.text) return false;
      const turn = ensure();
      const last = turn.parts[turn.parts.length - 1];
      if (last?.kind === 'reasoning') last.text += event.text;
      else if (event.text.trim()) begin(turn, { kind: 'reasoning', text: event.text });
      return false;
    }
    case 'toolPending': {
      const turn = ensure();
      turn.pending = event.name;
      turn.written = event.lines;
      return false;
    }
    case 'toolStart': {
      const turn = ensure();
      if (event.name === 'delegate') state.subagents.delete(event.callId);
      turn.pending = null;
      if (event.name === 'canvas') takeOut(turn, event.arguments.content);
      begin(turn, {
        kind: 'tool',
        callId: event.callId,
        name: event.name,
        arguments: event.arguments,
        output: null,
        isError: false,
      });
      return false;
    }
    case 'toolEnd': {
      if (!live || live.ended) return false;
      const turn = live;
      const index = turn.parts.findIndex((p) => p.kind === 'tool' && p.callId === event.callId);
      const part = turn.parts[index];
      if (part?.kind === 'tool') {
        turn.ends[index] ??= Date.now();
        part.output = event.output;
        part.isError = event.isError;
        if (event.widget) part.widget = event.widget;
      }
      if (turn.question?.callId === event.callId) turn.question = null;
      return false;
    }
    case 'question':
      ensure().question = { callId: event.callId, question: event.question, options: event.options };
      return false;
    case 'title': {
      const summary = state.conversations.find((c) => c.id === id);
      if (summary) summary.title = event.title;
      return false;
    }
    case 'notebook':
      // Not part of a turn: the Notebook tab and the chat's "Using:" line read it again.
      state.notebooks.set(event.projectId, Date.now());
      return false;
    case 'decisions':
      // Not part of a turn: the Decisions tab and the chat's "Using:" line read it again.
      state.decisions.set(event.projectId, Date.now());
      return false;
    case 'tasks':
      // Not part of a turn: the Tasks tab, the Projects page, Hoje and the chat's task cards read it again.
      state.tasks.set(event.projectId, Date.now());
      return false;
    case 'subagent': {
      const list = state.subagents.get(event.callId) ?? [];
      const previous = list[event.index];
      if (previous && previous.status !== 'running' && event.status === 'running') return false;
      list[event.index] = { title: event.title, status: event.status, activity: event.activity };
      state.subagents.set(event.callId, list);
      return false;
    }
    case 'usage':
      state.usage.set(id, { usage: event.usage, window: event.contextWindow });
      return false;
    case 'savingPoint':
      if (event.saving) ensure().savingPoint = Date.now();
      else if (live) live.savingPoint = undefined;
      return false;
    case 'compacting':
      ensure().compacting = true;
      return false;
    case 'compacted':
      ensure().compacting = false;
      return false;
    case 'retrying': {
      const turn = ensure();
      turn.retry = { reason: event.reason, attempt: event.attempt, attempts: event.attempts, until: event.until, ...(event.since ? { since: event.since } : {}) };
      // A call the failed attempt had begun to write is not coming.
      turn.pending = null;
      return false;
    }
    case 'withdrawn':
      if (live) withdraw(live, event.text, event.reasoning);
      return false;
    case 'retryEnded':
      if (live) live.retry = null;
      return false;
    case 'error':
      state.awaiting.delete(id);
      ensure().error = event.message;
      ensure().failedModels = event.failed ?? [];
      endSteps(ensure());
      return true;
    case 'done':
      state.awaiting.delete(id);
      if (live) endSteps(live);
      return true;
  }
}

/** Whether new chats start temporary (not saved to history), as Open WebUI allows. */
const temporaryDefault = flag('cortex.temporaryDefault', false);
export const temporaryByDefault = temporaryDefault.get;
export const setTemporaryByDefault = temporaryDefault.set;

/** Whether three follow-up questions are suggested after each answer (on unless turned off). */
const followUps = flag('cortex.followUps', true);
export const followUpsOn = followUps.get;
export const setFollowUps = followUps.set;

/** Suggest how the message being typed continues (off unless turned on: each pause is a request). */
const autocomplete = flag('cortex.autocomplete', false);
export const autocompleteOn = autocomplete.get;
export const setAutocomplete = autocomplete.set;

/** A short chime with the "reply ready" notification (off unless turned on). */
const finishSound = flag('cortex.finishSound', false);
export const finishSoundOn = finishSound.get;
export const setFinishSound = finishSound.set;

/** Notify when a reply finishes while the window is in the background (on unless turned off). */
const notifyFinished = flag('cortex.notifyFinished', true);
export const finishNotificationsOn = notifyFinished.get;
export const setFinishNotifications = notifyFinished.set;

/** Two soft notes, made on the spot (no sound file). */
export function playChime() {
  try {
    const ctx = new AudioContext();
    [660, 880].forEach((freq, i) => {
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.frequency.value = freq;
      const t = ctx.currentTime + i * 0.14;
      gain.gain.setValueAtTime(0.0001, t);
      gain.gain.exponentialRampToValueAtTime(0.18, t + 0.02);
      gain.gain.exponentialRampToValueAtTime(0.0001, t + 0.35);
      osc.connect(gain).connect(ctx.destination);
      osc.start(t);
      osc.stop(t + 0.4);
    });
    // The notes last half a second, but the device can take longer than a second to start.
    setTimeout(() => void ctx.close(), 6000);
  } catch {
    // No audio output: the notification is enough.
  }
}

/**
 * Chats outside Code default to Automatic, respecting a device's explicit Ask preference.
 */
export const chatApproval = choice<'ask' | 'auto'>('cortex.chatApproval', ['ask', 'auto'], 'auto');

/**
 * The mode a message of `conversationId` is sent with (`null`: the chat not sent yet, in the view
 * open now): the Code pill's for a chat with a working folder or on the Code home, else the Chat
 * setting's.
 */
export function codeApproval(conversationId: string | null): boolean {
  const summary = conversationId && state.conversations.find((c) => c.id === conversationId);
  return conversationId ? (summary ? Boolean(summary.workdir) : state.codeTasks.some((task) => task.conversations.includes(conversationId))) : pillarOf(state.view, state.conversations) === 'code';
}

export function approvalNow(conversationId: string | null): ApprovalMode {
  if (!codeApproval(conversationId)) return chatApproval.get();
  return conversationId ? modeOf(conversationId) : state.approval;
}

/**
 * Picks the Code mode shown on the pill: chat `conversationId`'s own when the pill is in a saved
 * chat, else the one new chats start with.
 */
export function setMode(mode: ApprovalMode, conversationId: string | null = null) {
  state.approval = mode;
  if (conversationId && state.conversations.some((c) => c.id === conversationId)) chatModes.set({ ...chatModes.get(), [conversationId]: mode });
  else approvalMode.set(mode);
}
