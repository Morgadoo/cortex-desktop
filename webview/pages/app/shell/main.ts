/**
 * The native chat app: a sidebar of conversations and projects, and a main area showing the home
 * screen, a conversation or a context page. Model calls happen in Rust (`src-tauri/src/chat`);
 * this page renders what it streams back.
 */
import './code-blocks';
import { openSearchMode } from '../chat/searchmode';
import { actionFor } from '../core/shortcuts';
import { api, type ApprovalRequest, type ChatEvent } from '../core/api';
import { makeRoom } from '../canvas/side-panel';
import { watchViewTools } from '../canvas/mcp-view';
import { watchMachineControl } from '../pages/machine-control';
import { watchEscToStop } from '../chat/stop-on-esc';
import { listen } from '../../../shared/tauri';
import { syncTotals } from '../core/sync-totals';
import type { SyncTotals } from '../core/generated/ipc';
import { recordStepTimes } from '../chat/transcript';
import { submissions } from '../chat/submissions';
import { refreshConversations } from '../chat/send';
import { composer } from '../chat/composer/index';
import { HomeView } from '../chat/home-view';
import { CompareView } from '../chat/compare-view';
import { viewCache } from '../chat/views';
import { refreshHistory } from '../chat/history';
import { APP_WINDOW_CHANGED } from '../canvas/app-view';
import { ChatView } from '../chat/chat-view';
import { RunView } from '../chat/run-view';
import { steerDelivered } from '../chat/queue';
import { give } from '../chat/drafts';
import { restoreWaiting, settleWaiting, turnEnded } from '../chat/turn-end';
import { errorText, providerError } from '../chat/error-text';
import { clear, h } from '../ui/h';
import { leave } from '../ui/motion';
import { toast } from '../ui/overlay';
import { installGlassLight } from '../ui/glass-light';
import { installGlass } from '../theme/glass';
import { startUiLanguage, translate } from '../core/i18n';
import { approveOutsideRuns, showOutsideRuns } from '../core/prefs';
import { newOutsideApprovals } from '../pages/activity-model';
import { installPerf, perfCount } from '../core/perf';
import { startWakeWord, stopWakeWord, wakePrefs } from '../voice/wakeword';
import { ConnectionsPage } from '../pages/connections';
import { reviewRecording } from '../pages/skills';
import { reloadAgents } from '../pages/agent-list';
import { TasksPage } from '../pages/tasks';
import { ChatsPage } from '../pages/chatspage';
import { libraryKey, type LibraryScope, type LibraryTab } from '../core/library';
import { openSettings } from '../settings/index';
import { OPEN_PRIVATE_SETTING } from '../core/privado';
import { openAbout } from './about';
import { reloadModels } from '../core/models';
import { composerModel } from '../chat/composer/answering';
import { applyTheme, storedTheme } from '../theme/theme';
import { stepZoom, applyBackdrop, backdropLayer } from '../theme/appearance';
import { applyEvent, changed, eventTopic, finishNotificationsOn, finishSoundOn, navigate, playChime, state, subscribe, type Page } from '../core/state';
import { initSpeech } from '../voice/warm';
import { refreshAudioSettings } from '../voice/audio';
import { voiceEvent } from '../voice/voice';
import { workdir } from '../core/prefs';
import { shouldShowWelcome, welcomeDone, welcomeResume } from '../core/welcome';
import { openWelcome } from '../pages/welcome';
import { askAboutFolders } from '../settings/allowed-folders';
import { showDataLocked } from './data-locked';
import { showDataNotice } from './data-notice';
import { noticeEncryption, noticeKeptVersions, noticeWaitingTools } from './start-notices';
import { callQuiet, invoke, reported, shown } from '../core/call';
import { openSearch } from './search';
import { renderSidebar } from './sidebar';
import { applyTaskStatus, loadCodeTasks, refreshBadges, startsWaiting, waitingNotice } from '../chat/code-status';
import { confidentialTasks } from '../core/work-state';
import { reconcileTasks } from '../chat/task-pr';
import type { CodeTaskStatus, ConversationSummary, LiveRun, TaskActivity } from '../core/generated/ipc';
import { newChat, openPillar, sidebar } from './nav';
import { ProjectsPage } from '../pages/projects';
import { watchActivity } from '../pages/activity';
import { RepoBoardPage } from '../pages/repo-board';
import { isPillar } from '../core/pillars';
import { applyColumnWidth, toggleColumnWidth } from '../chat/column-width';
import { activity } from '../ui/activity';

interface View {
  readonly el: HTMLElement;
  readonly key: string;
  /** Lists with per-visit filters must not reuse a previous visit in the same frame. */
  readonly historyEntry?: typeof state.view;
  update(): void;
  /** Redraws only the live turns of these chats, if shown; views without one ignore streaming frames. */
  updateLive?(ids: Set<string>): void;
  dispose?(): void;
}

/**
 * Set when this page runs in a chat's own window (chat_open_chat_window): it shows that chat with
 * the sidebar folded, and leaves app-wide duties (links, wake word, tray, notifications) to the
 * main window so nothing happens twice.
 */
const SOLO_CHAT: string | null = (window as unknown as { __CORTEX_SOLO_CHAT?: string }).__CORTEX_SOLO_CHAT ?? null;

const main = h('main', { class: 'main' });
let view: View | null = null;

function viewKey(): string {
  const v = state.view;
  if (v.kind === 'chat') return `chat:${v.id}`;
  if (v.kind === 'compare') return `compare:${v.columns.map((c) => c.id).join(',')}`;
  if (v.kind === 'page' && (v.page === 'chats' || v.page === 'agents') && v.scope) return `page:${v.page}:${v.scope}`;
  if (v.kind === 'page') return v.page === 'scheduled' ? 'page:scheduled:' : v.page === 'library' ? libraryKey(v.tab, v.scope) : `page:${v.page}`;
  if (v.kind === 'agent') return `agent:${v.id}`;
  if (v.kind === 'board') return `board:${v.repoId}`;
  if (v.kind === 'run') return `run:${v.id}`;
  // Without the tab: switching tabs updates the page, which keeps its header and an edit in progress.
  if (v.kind === 'project') return `project:${v.id}`;
  return `home:${v.projectId ?? ''}:${v.agentId ?? ''}:${v.code ? 'code' : ''}${v.scope ?? ''}`;
}

/**
 * The chats shown running in the sidebar when it was last drawn: the only thing a streaming
 * event can change there (shell/nav.ts draws a dot for each).
 */
let sidebarRunning = '';
function runningChats(): string {
  return (
    [...state.live]
      // Outside runs (`run:<id>`) are not chats of the sidebar.
      .filter(([id, live]) => !live.ended && !live.error && !id.startsWith('run:'))
      .map(([id]) => id)
      .sort()
      .join(',')
  );
}

/** A streaming frame: only the live turns of the chats in `ids`, if the view shows them. */
function renderLive(ids: Set<string>) {
  view?.updateLive?.(ids);
}

// Store a return position on the history entry, so two visits with the same filter are independent.
const positions = new WeakMap<typeof state.view, { top: number; row: string }>();
main.addEventListener(
  'click',
  (event) => {
    const row = (event.target as Element).closest<HTMLElement>('[data-return-row]')?.dataset.returnRow;
    if (row && view) positions.set(state.view, { top: view.el.scrollTop, row });
  },
  true
);

function restoreListPosition(el: HTMLElement) {
  const saved = positions.get(state.view);
  if (!saved || !el.isConnected) return;
  const row = el.querySelector<HTMLElement>(`[data-return-row="${CSS.escape(saved.row)}"]`);
  if (!row) return;
  positions.delete(state.view);
  const group = row.closest<HTMLDetailsElement>('details.code-group');
  if (group) group.open = true;
  el.scrollTop = saved.top;
  row.focus({ preventScroll: true });
}

let pendingView: string | null = null;

function renderMain() {
  const key = viewKey();
  if (pendingView === key) return;
  pendingView = null;
  if (view && view.key === key && (!view.historyEntry || view.historyEntry === state.view)) {
    view.update();
    return;
  }
  view?.dispose?.();
  view = null;
  viewCache.chat = null;
  viewCache.home = null;
  const v = state.view;
  if (v.kind === 'chat') {
    const chat = new ChatView(v.id);
    viewCache.chat = chat;
    view = chat;
  } else if (v.kind === 'page') {
    const page = pageView(v.page, v.tab ?? 'all', v.scope ?? 'all');
    if (page instanceof Promise) return loadView(key, page);
    view = page;
  } else if (v.kind === 'compare') {
    view = new CompareView(v.prompt, v.columns);
  } else if (v.kind === 'agent') {
    return loadView(
      key,
      import('../pages/agents').then(
        ({ AgentPage }) =>
          () =>
            new AgentPage(v.id, (agentId) => navigate({ kind: 'home', agentId }))
      )
    );
  } else if (v.kind === 'board') {
    view = new RepoBoardPage(v.repoId);
  } else if (v.kind === 'run') {
    view = new RunView(v.id);
  } else if (v.kind === 'project') {
    return loadView(
      key,
      import('../pages/project-home').then(
        ({ ProjectHome }) =>
          () =>
            new ProjectHome(v.id)
      )
    );
  } else {
    const home = new HomeView(v.projectId ?? null, v.agentId ?? null, v.code ?? false);
    viewCache.home = home;
    view = home;
  }
  mountView(view);
}

// Constructors start listeners and timers. Only construct a page still on screen.
function loadView(key: string, pending: Promise<() => View>) {
  pendingView = key;
  clear(main, backdropLayer());
  void reported(
    pending.then((create) => {
      if (pendingView !== key || viewKey() !== key) return;
      pendingView = null;
      view = create();
      mountView(view);
    })
  ).catch(() => {
    if (pendingView === key) pendingView = null;
  });
}

function mountView(view: View) {
  const v = state.view;
  clear(main, backdropLayer(), view.el);
  view.el.addEventListener(
    'list-ready',
    () => {
      if (state.view === v) restoreListPosition(view.el);
    },
    { once: true }
  );
  restoreListPosition(view.el);
}

/** A full page. Knowledge outside a project is all in the Library, at one of its tabs. */
function pageView(page: Page, tab: LibraryTab, scope: LibraryScope): View | Promise<() => View> {
  switch (page) {
    case 'connections':
      return new ConnectionsPage();
    case 'agents':
      return import('../pages/agents').then(
        ({ AgentsPage }) =>
          () =>
            new AgentsPage()
      );
    case 'chats':
      return new ChatsPage();
    case 'scheduled':
      return new TasksPage();
    case 'performance':
      return import('../pages/performance').then(({ performancePage }) => performancePage);
    case 'activity':
      return import('../pages/activity-page').then(
        ({ ActivityPage }) =>
          () =>
            new ActivityPage()
      );
    case 'projects':
      return new ProjectsPage();
    case 'packages':
      return import('../pages/packages').then(
        ({ PackagesPage }) =>
          () =>
            new PackagesPage()
      );
    case 'library':
      return import('../pages/library').then(
        ({ LibraryPage }) =>
          () =>
            new LibraryPage(tab, scope)
      );
  }
}

type AppLink = { kind: 'new'; prompt: string; model: string | null; mode: 'work' | 'code' | null } | { kind: 'open'; conversationId: string };

/** Applies a link that opened the app or arrived while it ran. */
async function takeLink(modelsReady?: Promise<void>) {
  const link = await invoke<AppLink | null>('chat_take_link').catch(() => null);
  if (!link) return;
  if (link.kind === 'open') {
    if (!state.conversations.some((c) => c.id === link.conversationId)) await refreshConversations();
    const found = state.conversations.find((c) => c.id === link.conversationId);
    // The sidebar follows: a Code session's link selects Code (`core/pillars.ts`).
    if (found) navigate({ kind: 'chat', id: link.conversationId });
    else toast('That chat is not here.', 'error');
    return;
  }
  await modelsReady;
  navigate(link.mode === 'code' ? { kind: 'home', code: true } : { kind: 'home' });
  if (link.model) {
    // Once the home view has attached the composer, which shows the default model.
    const wanted = link.model;
    if (state.models.some((m) => m.reference === wanted))
      requestAnimationFrame(() =>
        requestAnimationFrame(() => {
          state.model = wanted;
          composer.renderBar();
        })
      );
    else toast(`The link asks for ${link.model}, which is not set up here; using ${state.model ?? 'your default'}.`);
  }
  give(composer, link.prompt);
  composer.renderBar();
  setTimeout(() => composer.focus());
  if (link.prompt) toast('Opened from a link. Check the message, then send it.');
}

async function startWake() {
  try {
    await startWakeWord((request) => {
      void callQuiet('chat_show_window');
      navigate({ kind: 'home' });
      setTimeout(() => {
        if (request) {
          composer.setText(request);
          void composer.submit();
        } else composer.startVoice();
      }, 100);
    });
  } catch (e) {
    toast(`The wake word needs the microphone: ${String(e)}`, 'error');
  }
}

/** A desktop notification for a reply that finished while the window was in the background. */
function notifyFinished(id: string, failed: boolean) {
  const summary = state.conversations.find((c) => c.id === id);
  // Scheduled tasks post their own notification.
  if (summary?.taskId) return;
  if (summary?.confidential) {
    const body = failed ? 'Interrupted' : 'Answer ready';
    void callQuiet('chat_notify', { title: 'Cortex', body: translate(body) ?? body });
    if (finishSoundOn()) playChime();
    return;
  }
  const live = state.live.get(id);
  const text = (live?.parts ?? [])
    .filter((p): p is Extract<typeof p, { kind: 'text' }> => p.kind === 'text')
    .map((p) => p.text)
    .join(' ');
  const plain = text
    .replace(/```[\s\S]*?```/g, ' [code] ')
    .replace(/[#*_`>|]/g, '')
    .replace(/\s+/g, ' ')
    .trim();
  // Never the raw error: a desktop notification has no Details to keep it under.
  const why = live?.error ? errorText(live.error) : 'The reply could not finish.';
  const body = failed ? (translate(why) ?? why) : plain || (translate('Your answer is ready.') ?? 'Your answer is ready.');
  void callQuiet('chat_notify', { title: summary?.title || 'Cortex', body });
  if (finishSoundOn()) playChime();
}

/**
 * A code task started waiting for the person while it is not on screen: a toast in the window,
 * and a desktop notification when the window is in the background (as for a finished reply).
 */
function tellWaiting(before: TaskActivity | undefined, status: CodeTaskStatus) {
  if (SOLO_CHAT || status.activity.kind !== 'needsYou' || !startsWaiting(before, status.activity)) return;
  const task = state.codeTasks.find((t) => t.id === status.taskId);
  if (!task) return;
  const onScreen = state.view.kind === 'chat' && task.conversations.includes(state.view.id);
  const title = confidentialTasks([task], state.conversations).has(task.id) ? (translate('A confidential chat') ?? 'A confidential chat') : task.title;
  const text = waitingNotice(title, status.activity.reason, task.lastRun?.unverified);
  if (!onScreen) toast(text);
  if (!document.hasFocus() && finishNotificationsOn()) void callQuiet('chat_notify', { title, body: text });
}

/**
 * What the page does with each event a turn streams (`chat://event`). Exported so the render
 * measurement (core/perf.ts) replays a synthetic answer through this same path.
 */
export function onChatEvent(event: ChatEvent) {
  voiceEvent(event);
  const id = event.conversationId;
  // A run started outside the window (R6.25): drawn as it streams, kept after it ends for its
  // read-only view, with no notification, unread mark or conversation of its own to reload.
  if (id.startsWith('run:')) {
    const had = state.live.has(id);
    const ended = applyEvent(event);
    changed(ended ? 'all' : eventTopic(event, !had && state.live.has(id)));
    return;
  }
  if (submissions.receive(event)) {
    // No saved prompt to continue. The sender restores the draft.
    state.live.delete(id);
    state.awaiting.delete(id);
    if (event.type === 'error') toast(providerError(event.message)?.said ?? event.message, 'error');
    changed();
    return;
  }
  // A scheduled run starts a conversation the page has not seen yet.
  if (event.type === 'started' && !state.conversations.some((c) => c.id === id)) void refreshConversations();
  const had = state.live.has(id);
  if (event.type === 'steered') steerDelivered(id, event.text);
  const ended = applyEvent(event);
  composer.afterAsking(event);
  if (ended) {
    const live = state.live.get(id);
    if (live) recordStepTimes(id, live.starts, live.ends);
    // A failed turn keeps its live state, so the partial reply and the error stay on screen
    // until the next send; a finished one is replaced by what was saved.
    const failed = event.type === 'error';
    if (!SOLO_CHAT && (failed || (event.type === 'done' && !event.cancelled)) && !document.hasFocus() && finishNotificationsOn()) notifyFinished(id, failed);
    void refreshConversations();
    const chat = viewCache.chat;
    settleWaiting(id, event.type === 'done' && !event.cancelled, !!SOLO_CHAT || chat?.key === `chat:${id}`);
    // A chat ended while the user is looking elsewhere (another chat, a page, the new-chat
    // page): the sidebar marks it unread. Its view may still be cached, so ask what is shown.
    const onScreen = state.view.kind === 'chat' && state.view.id === id;
    if (!onScreen && (failed || (event.type === 'done' && !event.cancelled))) {
      void callQuiet('chat_set_conversation', { update: { id, unread: true } }).then(() => refreshConversations());
    }
    if (chat && chat.key === `chat:${id}`) {
      void chat.finished().then((saved) => {
        if (state.live.get(id) !== live) return;
        if (!failed) state.live.delete(id);
        chat.renderTranscript();
        chat.update();
        if (event.type === 'done' && !event.cancelled) {
          chat.showMade();
          chat.readLatestAloud();
        }
        turnEnded(id, event.type === 'done' && !event.cancelled, saved);
      });
    } else {
      if (!failed) state.live.delete(id);
      if (failed) toast(errorText(event.message), 'error');
    }
  }
  changed(ended ? 'all' : eventTopic(event, !had && state.live.has(id)));
}

// ---------------------------------------------------------------------------------------------
// Startup

declare global {
  interface Window {
    /** The app version, set by main_window.rs before the page loads. */
    cortexVersion?: string;
    /** "Cortex v<version>", plus " · dev <commit>" outside release builds; set by main_window.rs. */
    cortexBuildLabel?: string;
    /** The optional build features (`core/features.ts`), set by `webview.rs → features_script`. */
    cortexFeatures?: string[];
  }
}

async function start() {
  // The novo3d mark while the chats, agents and models load; it fades in only if that takes a
  // moment (the stylesheet), and leaves before the first full draw.
  const splash = h('div', { class: 'boot-splash', role: 'status', 'aria-label': 'Starting Cortex…' }, activity('waiting', 128));
  document.body.append(splash);
  const splashAt = performance.now();
  // Start local reads while the interface language loads. Only publish translated UI.
  const locked = api.dataLock().catch(() => null);
  const initial = Promise.all([api.instructions().catch(() => state.instructions), api.projects().catch(() => []), api.conversations().catch(() => [])]);
  await startUiLanguage();
  void refreshAudioSettings().then(initSpeech);
  applyTheme(storedTheme());
  // Nothing saved can be opened: say so, and nothing that would start over.
  const lock = await locked;
  if (lock?.everything) {
    splash.remove();
    showDataLocked(lock);
    return;
  }
  window.matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => applyTheme(storedTheme()));
  try {
    state.workdir = workdir.get();
  } catch {
    /* per-device convenience only */
  }

  document.body.append(h('div', { class: 'app' }, sidebar, main));
  applyBackdrop();
  applyColumnWidth();
  subscribe((topics) => {
    const running = runningChats();
    if (topics.all || running !== sidebarRunning) {
      sidebarRunning = running;
      perfCount('sidebar');
      renderSidebar();
    }
    if (topics.all) {
      perfCount('main');
      renderMain();
    } else renderLive(topics.live);
  });
  // The render measurement, only when its flag is on (docs/performance.md).
  installPerf({
    feed: onChatEvent,
    open: (id) => {
      const from = state.view;
      navigate({ kind: 'chat', id }, false);
      return () => {
        state.live.delete(id);
        navigate(from, false);
      };
    },
    background: (ids) => {
      const at = new Date().toISOString();
      const fake = ids.map(
        (id): ConversationSummary => ({
          id,
          title: id,
          archived: false,
          tags: [],
          projectId: null,
          workdir: null,
          agentId: null,
          taskId: null,
          codeTaskId: null,
          unread: false,
          pinned: false,
          createdAt: at,
          updatedAt: at,
          tokens: 0,
          cost: 0,
          estimatedCost: 0,
          model: null,
          preview: '',
          bookmarks: [],
          shareWithProject: false,
          confidential: false,
        })
      );
      state.conversations = [...fake, ...state.conversations];
      changed();
      return () => {
        for (const id of ids) state.live.delete(id);
        state.conversations = state.conversations.filter((c) => !ids.includes(c.id));
        changed();
      };
    },
  });

  void listen<ChatEvent>('chat://event', onChatEvent).then(restoreWaiting);
  window.addEventListener('chat:conversations-changed', () => void refreshConversations());
  // A code task's status changed (queued, working, needs you, to review, its PR…): its badge
  // follows, and the task's record too when the status is about what it records.
  void listen<CodeTaskStatus>('chat://code-task', (status) => {
    const before = state.taskStatus.get(status.taskId);
    if (applyTaskStatus(status)) void loadCodeTasks().then(() => refreshBadges(status.taskId));
    else refreshBadges(status.taskId);
    tellWaiting(before, status);
  });
  // Which tools show their MCP server's interface in the chat (R6.10).
  watchViewTools();
  watchMachineControl();
  // Esc stops the open chat's reply when nothing else answers it (U2-12).
  watchEscToStop();
  // The glass material's light near the pointer, and the pause of its glow (ui/glass-light.ts).
  installGlassLight();
  installGlass();
  void listen<ApprovalRequest>('tool:approval_request', (request) => {
    state.approvals.push(request);
    changed();
  });
  void listen<{ request_id: string }>('tool:approval_resolved', ({ request_id }) => {
    state.approvals = state.approvals.filter((a) => a.request_id !== request_id);
    changed();
  });
  // Every window with a chat shows app cards, and they ask again when an app's window comes or goes.
  void listen('chat://app-window', () => window.dispatchEvent(new CustomEvent(APP_WINDOW_CHANGED)));
  // App-wide duties stay with the main window (see SOLO_CHAT).
  if (!SOLO_CHAT) {
    // The app menu's Settings item (Ctrl+,) and the tray route here.
    void listen('chat://open-settings', () => {
      if (!document.querySelector('.modal .settings')) void openSettings();
    });
    // A Privado refusal's link (`core/privado.ts`).
    window.addEventListener(OPEN_PRIVATE_SETTING, () => {
      if (!document.querySelector('.modal .settings')) void openSettings('model', 'private-internet-search');
    });
    // The tray's About Cortex.
    void listen('chat://open-about', () => openAbout());
    // Links into the app (cortex://new?prompt=…, cortex://chat/<id>): the prompt is typed, never sent.
    void listen('chat://link', () => void takeLink());
    // The wake word: "Hey Cortex, …" asks in a new chat; "Hey Cortex" alone starts a voice conversation.
    if (wakePrefs().enabled) void startWake();
    window.addEventListener('cortex:wake-word-changed', () => {
      stopWakeWord();
      if (wakePrefs().enabled) void startWake();
    });
    // A task recording was stopped from its pill: turn it into a skill.
    void listen<{ seconds: number; steps: number }>('chat://recorded', (status) => reviewRecording(status));
    // Background sync brought changes from another device.
    void listen<SyncTotals>('chat://synced', (did) => {
      window.dispatchEvent(new Event('chat:conversations-changed'));
      toast(`Synced from your other devices: ${syncTotals(did)}`);
    });
    void listen<number>('chat://sync-kept', () => noticeKeptVersions());
    void listen<string>('chat://quick-ask', (query) => {
      navigate({ kind: 'home' });
      composer.setText(query);
      void composer.submit();
    });
  }

  document.addEventListener('keydown', (e) => {
    const mod = e.ctrlKey || e.metaKey;
    // Rebindable shortcuts (Settings → Shortcuts and keyboard); a field being recorded wins.
    if (document.querySelector('.shortcut-recording')) return;
    const found = actionFor(e);
    // These act where they apply (the message box, the conversation), so focus keys still work elsewhere.
    const action = found === 'promptHistory' || found === 'toggleSteps' || found === 'cycleMode' ? null : found;
    if (action) {
      e.preventDefault();
      if (action === 'settings') {
        if (!document.querySelector('.modal .settings')) void openSettings();
      } else if (/^chat[1-9]$/.test(action)) {
        // The chats in the sidebar, in order.
        const target = [...document.querySelectorAll<HTMLElement>('.sidebar [data-chat-id]')][Number(action.slice(4)) - 1];
        if (target?.dataset.chatId) navigate({ kind: 'chat', id: target.dataset.chatId });
      } else if (action === 'search') openSearch();
      else if (action === 'searchAll') openSearchMode();
      else if (action === 'newChat') newChat();
      else if (action === 'columnWidth') toggleColumnWidth();
      else if (action === 'sidebar') {
        state.sidebarCollapsed = !state.sidebarCollapsed;
        changed();
      } else if (isPillar(action)) openPillar(action);
      return;
    }
    if (mod && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'f' && viewCache.chat && !document.querySelector('.modal')) {
      e.preventDefault();
      viewCache.chat.history.findDialog();
      return;
    }
    // Zoom the interface: Ctrl+= (or Ctrl++), Ctrl+-, Ctrl+0.
    if (mod && !e.altKey && (e.key === '=' || e.key === '+' || e.key === '-' || (e.key === '0' && !e.shiftKey))) {
      e.preventDefault();
      stepZoom(e.key === '0' ? 0 : e.key === '-' ? -1 : 1);
      return;
    }
    if (mod && e.shiftKey && e.key.toLowerCase() === 'o') {
      e.preventDefault();
      newChat();
    }
  });

  window.addEventListener('resize', makeRoom);

  const [instructions, projects, conversations] = await initial;
  state.instructions = instructions;
  state.projects = projects;
  state.conversations = conversations;
  // Tasks whose worktree vanished or whose branch was merged meanwhile are put right first.
  void reconcileTasks();
  if (SOLO_CHAT) {
    state.sidebarCollapsed = true;
    document.body.classList.add('solo-window');
    navigate({ kind: 'chat', id: SOLO_CHAT }, false);
  } else changed();
  const modelsReady = reported(reloadModels())
    .then(() => {
      // A linked or detached chat may already have attached its composer.
      if (state.view.kind === 'chat') state.model = composerModel(state.view.id, state.conversations, state.models, state.defaultModel, state.model);
    })
    .catch(shown);
  void api
    .skills()
    .then((skills) => {
      state.skills = skills;
      changed();
    })
    .catch(() => undefined);
  // watchActivity owns the initial scheduled-task read, independently of agents.
  const initialAgents = state.agents;
  void api
    .agents()
    .then((agents) => {
      if (state.agents !== initialAgents) return;
      state.agents = agents;
      changed();
    })
    .catch(() => undefined);
  // The Activity list's scheduled tasks, kept current by their events (R6.18).
  if (!SOLO_CHAT) watchActivity();
  // Runs started outside the window, from the live-run registry (R6.25).
  const notified = new Set<string>();
  function updateRuns(runs: LiveRun[]) {
    state.liveRuns = runs;
    if (!SOLO_CHAT && showOutsideRuns.get() && approveOutsideRuns.get()) {
      for (const _id of newOutsideApprovals(runs, notified)) {
        const body = 'Your terminal run needs your approval.';
        void callQuiet('chat_notify', { title: 'Cortex', body: translate(body) ?? body });
      }
    }
    changed();
  }
  void listen<LiveRun[]>('chat://live-runs', updateRuns);
  const initialRuns = state.liveRuns;
  void invoke<LiveRun[]>('chat_live_runs')
    .then((snapshot) => {
      if (state.liveRuns === initialRuns) updateRuns(snapshot);
    })
    .catch(() => undefined);
  // A manager agent changed its organization (manage_agents): the lists follow.
  void listen<null>('chat://agents-changed', () => void reloadAgents().catch(() => undefined));
  void refreshHistory();
  // Another window, or a chat deleted there, can have changed it.
  window.addEventListener('focus', () => void refreshHistory());
  // Not shown yet (it waits 250 ms to fade in): gone at once rather than flashing to fade out.
  if (performance.now() - splashAt < 250) splash.remove();
  else leave(splash);
  if (SOLO_CHAT) return;
  void takeLink(modelsReady);
  // A data folder from before v1 was set aside at start: said once, before the welcome it brings back.
  await showDataNotice();
  // A fresh profile gets the welcome (core/welcome.ts); the providers are asked only until it is done.
  const resumeAt = welcomeResume.get() || null;
  const providers = welcomeDone.get() ? [] : await api.providers().catch(() => []);
  if (shouldShowWelcome({ done: welcomeDone.get(), resumeAt, providers })) openWelcome(resumeAt ?? 'place');
  else {
    await askAboutFolders();
    const said = await noticeEncryption();
    await modelsReady;
    // The files that wait may be why there is no model.
    if (said !== 'asks' && state.modelsLoaded && !state.models.length) void openSettings('model', 'providers-and-api-keys');
    else if (!said) await noticeWaitingTools();
  }
}

void start();
