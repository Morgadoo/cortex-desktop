/** The conversation view: its transcript, live turn, usage meter and side panel. */
import { chatColumn } from '../canvas/live-app';
import { avatar } from '../ui/agent-avatar';
import { openOutputsPanel } from '../canvas/outputs';
import { enableAskAboutSelection } from '../canvas/canvas';
import { closePanel, setPanelHost } from '../canvas/side-panel';
import { closePanelOnEsc } from './stop-on-esc';
import { loadChanges, openChanges, openFiles, openDebug } from './changes';
import { openFolderPoints } from './folder-points';
import { openTerminal } from './terminal';
import { environmentItems, loadEnvironment } from './task-environment';
import type { TaskEnvironmentView } from '../core/generated/ipc';
import { invoke, shown } from '../core/call';
import { ChatHistory } from './chat-history';
import { chatPage, saveChatPage } from './chat-page';
import { conversationMenu } from './conversation-menu';
import { usageMeter } from './usage-meter';
import { PlanPanel } from './plan-panel';
import { textOf } from './transcript';
import { bookmarked, scrollToTurn } from './turn-actions';
import { autoPlay } from './speech';
import { followEdits } from './open-edits';
import { LiveTurnView } from './live-turn';
import { FollowBottom } from './follow-bottom';
import { readBack } from './history-window';
import { pendingUser, refreshConversations, send, temporaryChats } from './send';
import { popOptimistic } from './submissions';
import { translate } from '../core/i18n';
import { userParts } from './composer/composer';
import { composer } from './composer/current';
import { keepingCardFocus } from './approval-focus';
import { approvalPointer, renderApprovals, renderQuestion } from './approvals';
import { queueNotice } from './code-status';
import { taskAgentLine } from './task-agent';
import { taskMeter } from './task-meter';
import { avatarHue } from './home-view';
import { api, type ChatEvent, type ContextInUse, type Conversation, type Project } from '../core/api';
import { inUseItems, leftOutNote } from '../core/context-in-use';
import { plural } from '../core/plural';
import { actionFor } from '../core/shortcuts';
import { arrange, clear, h } from '../ui/h';
import { KeptBar, pressed } from '../ui/kept-row';
import { icon } from '../ui/icons';
import { projectIcon } from '../ui/project-icon';
import { popover, toast } from '../ui/overlay';
import { applyEvent, changed, navigate, replyPending, state } from '../core/state';
import { openProject } from '../core/project-page';
import { trigger } from '../ui/ui';
import { showContext } from './chat-settings';
import { showAdvanced, showDisclaimer } from '../core/prefs';
import { visible } from './simple-mode';
import { codeHeader, crumbLabels } from './code-header';
import { columnWidthButton } from './column-width';
import { scrollBehavior } from '../ui/motion';
import { ChatMachineScreen } from './machine-screen';
import { askAbout } from './ask-about';
import { dateTime } from '../core/locale';

export class ChatView {
  readonly el = h('div', { class: 'chat' });
  readonly key: string;
  conversation: Conversation | null = null;
  /** What the header shows, which stays while it is drawn again. */
  private readonly kept = new KeptBar(h('header', { class: 'chat-header' }), ['crumbs', 'header-actions']);
  private header = this.kept.el;
  /** The agent's computer, live beside the steps, for an agent with one (`agent-computer-ux`). */
  private machineScreen = new ChatMachineScreen(
    this.id,
    () => this.el.offsetParent !== null,
    () => this.conversation?.agentId
  );
  private scroller = h('div', { class: 'chat-scroll' });
  readonly history: ChatHistory;
  private generation = 0;
  private readonly ready: Promise<Conversation | undefined>;
  private transcript = h('div', { class: 'transcript' });
  private liveSlot = h('div', {});
  private overlay = h('div', { class: 'composer-overlay' });
  private bottom = h('div', { class: 'chat-bottom' });
  private jump = h('button', { class: 'jump-btn', title: 'Scroll to bottom' }, icon('arrowDown', 18));
  /** The prompt of the part being read, pinned at the top once it scrolls away (Vibe's sticky prompt). */
  private sticky = h('button', { class: 'sticky-prompt' });
  private stickyTarget: HTMLElement | null = null;
  private readonly plan = new PlanPanel();
  private readonly planPanel = this.plan.el;
  private sidePanel = h('aside', { class: 'side-panel' });
  /** A code task's run commands (R3.5's Prepare, Run, Tests) for the header's ⋯ menu. */
  private runItems: HTMLElement[] = [];
  /** Files changed in the session's folder: undefined until asked, null while asking, -1 without git. */
  private changeCount: number | null | undefined = undefined;
  /** The chat's code task environment (R3.5): undefined until asked, null when it is no task's. */
  private environment: TaskEnvironmentView | null | undefined = undefined;
  /** Follows the end of the chat while it grows, unless the person scrolled away. */
  private follow: FollowBottom;
  /** The streaming reply's view, kept across frames so only what changed is redrawn. */
  private liveView: LiveTurnView | null = null;
  /** What the plan panel shows, so it is redrawn only when that changes. */
  /** What the chat uses from its project (the "Using:" line), and what it was asked for. */
  private used: ContextInUse | null = null;
  private usedKey = '';
  constructor(private id: string) {
    this.key = `chat:${id}`;
    // Which chat the turns belong to, for opening a citation at a message (turn-actions.ts).
    this.transcript.dataset.chat = id;
    this.scroller.append(chatColumn(this.scroller, this.transcript, this.liveSlot));
    this.sticky.addEventListener('click', () => this.stickyTarget?.scrollIntoView({ behavior: scrollBehavior(), block: 'start' }));
    this.history = new ChatHistory(
      id,
      this.transcript,
      this.scroller,
      () => this.conversation,
      () => this.ready,
      () => this.refresh(false)
    );
    this.scroller.addEventListener('scroll', () => this.updateSticky());
    // Ctrl+O folds or unfolds every activity group at once.
    this.el.addEventListener('keydown', (e) => {
      if (actionFor(e) === 'toggleSteps') {
        e.preventDefault();
        const groups = [...this.transcript.querySelectorAll<HTMLDetailsElement>('details.activity'), ...this.liveSlot.querySelectorAll<HTMLDetailsElement>('details.activity')];
        const open = groups.some((g) => !g.open);
        groups.forEach((g) => (g.open = open));
      }
    });
    this.follow = new FollowBottom(
      this.scroller,
      (distance) => this.jump.classList.toggle('visible', distance > 300),
      () => this.history.lastMade()
    );
    this.jump.addEventListener('click', () => this.scrollToBottom(true));
    enableAskAboutSelection(this.scroller, (quote, artifactId) => void askAbout(quote, artifactId));
    // Coding sessions read like Vibe Code: "Send a message".
    composer.attach(id, state.conversations.find((c) => c.id === id)?.workdir ? 'Send a message' : 'Type / for quick access');
    this.bottom.append(this.jump, this.overlay, composer.el);
    setTimeout(() => document.activeElement === document.body && composer.focus()); // A moved field loses the keyboard.
    if (showDisclaimer.get()) this.bottom.append(h('div', { class: 'disclaimer' }, 'AI can make mistakes. Check answers.'));
    this.el.append(this.header, this.planPanel, this.sticky, this.scroller, this.bottom, this.sidePanel);
    // Apps open beside the conversation; Escape closes the panel when it is Esc's (`esc-order.ts`).
    setPanelHost((content) => {
      clear(this.sidePanel, content);
      this.el.classList.toggle('with-panel', content !== null);
    });
    closePanelOnEsc(this.el, closePanel);
    this.ready = this.refresh(true);
  }
  /** An agent's chat takes a colour from its avatar (OpenBot's bubble colours). */
  private tintForAgent() {
    const agent = this.conversation?.agentId ? state.agents.find((a) => a.id === this.conversation!.agentId) : undefined;
    this.el.classList.toggle('agent-tinted', Boolean(agent));
    if (agent) this.el.style.setProperty('--agent-hue', String(avatarHue(agent.avatar || agent.name)));
    else this.el.style.removeProperty('--agent-hue');
  }

  async refresh(scroll: boolean) {
    const generation = ++this.generation;
    let saved: Conversation | undefined;
    try {
      saved = await api.historyPage(this.id);
      if (generation !== this.generation) return;
      const anchor = !scroll && this.history.anchor();
      if (anchor && anchor.index >= 0 && saved.older && saved.turns[0]!.index > anchor.index) {
        const page = saved;
        if (
          !(await readBack(
            page,
            (before) => api.historyPage(this.id, before),
            () => page.turns[0]!.index <= anchor.index
          ))
        )
          saved = await api.conversation(this.id);
      }
      if (generation !== this.generation) return;
      this.conversation = saved;
      followEdits(saved);
      if (saved.temporary) temporaryChats.add(this.id);
      if (!state.usage.has(this.id)) state.usage.set(this.id, { usage: saved.usage, window: 0 });
      // A turn running since before this window opened (or reloaded): what it streamed so far.
      if (this.conversation.running && !state.live.get(this.id)?.seenStart) {
        const before = state.live.get(this.id);
        const events = await invoke<ChatEvent[]>('chat_live_events', { conversationId: this.id }).catch(() => [] as ChatEvent[]);
        if (generation !== this.generation) return;
        // The replay holds everything so far, including what already arrived here: start over from it.
        if (events.length && state.live.get(this.id) === before && !before?.ended && this.conversation === saved && !events.some((e) => e.type === 'done' || e.type === 'error')) {
          state.live.delete(this.id);
          for (const e of events) applyEvent(e);
        }
      }
      bookmarked.set(this.id, new Set(this.conversation.bookmarks ?? []));
      pendingUser.delete(this.id);
      // Opening a conversation that finished in the background marks it read.
      const summary = state.conversations.find((c) => c.id === this.id);
      if (summary?.unread && !state.live.has(this.id)) {
        summary.unread = false;
        void api.updateConversation({ id: this.id, unread: false }).then(() => changed());
      }
    } catch {
      if (generation !== this.generation || this.conversation) return;
      this.conversation = {
        id: this.id,
        title: '',
        projectId: null,
        workdir: null,
        folders: [],
        model: null,
        pinned: false,
        turns: [],
        running: true,
        usage: { inputTokens: 0, outputTokens: 0, cost: 0, estimatedCost: 0, brokenCost: 0, contextTokens: 0, cachedTokens: 0 },
        compactedBefore: null,
        agentId: null,
        archived: false,
        params: { temperature: null, maxTokens: null, instructions: '' },
        bookmarks: [],
        versions: [],
      };
    }
    const optimistic = pendingUser.get(this.id);
    if (optimistic && this.conversation.turns.length === 0) {
      this.conversation.turns.push({ role: 'user', parts: userParts(optimistic.text, optimistic.images), index: -1, time: new Date().toISOString(), rating: 0 });
    }
    this.tintForAgent();
    this.renderTranscript();
    this.update();
    if (scroll) {
      this.follow.jump('auto');
      this.follow.rest();
    }
    void this.machineScreen.sync();
    return saved;
  }

  removeOptimistic() {
    if (popOptimistic(this.conversation?.turns)) this.renderTranscript();
  }

  /**
   * An edit was sent: the old question and everything after it leave the screen at once, with
   * the new one in their place (the earlier version stays behind its arrows). Returns what puts
   * them back when the send is refused.
   */
  replaceFrom(index: number, text: string): () => void {
    const c = this.conversation;
    if (!c) return () => {};
    const before = c.turns;
    c.turns = before.filter((t) => t.index < index);
    this.addOptimistic(text);
    return () => {
      c.turns = before;
      if (this.conversation === c) this.renderTranscript();
    };
  }

  addOptimistic(text: string, images: { mediaType: string; data: string }[] = []) {
    this.conversation?.turns.push({ role: 'user', parts: userParts(text, images), index: -1, time: new Date().toISOString(), rating: 0 });
    this.renderTranscript();
    // A failed reply is in the transcript now, and leaves the live slot with it.
    this.patchLive();
    this.scrollToBottom(true);
  }

  renderTranscript() {
    this.changeCount = undefined;
    this.environment = undefined;
    // Around all of it: a message that stays gives up what it said while the new one is made.
    keepingCardFocus(this.transcript, () => this.history.renderTranscript(), '.turn', 'data-turn');
  }

  private renderHeader() {
    const c = this.conversation;
    const summary = state.conversations.find((s) => s.id === this.id);
    const named = summary?.title || c?.title;
    const title = named || 'New chat';
    const project = state.projects.find((p) => p.id === (summary ? summary.projectId : c?.projectId));
    const workdir = summary?.workdir ?? c?.workdir;
    const titleBtn = h('button', { class: 'crumb-title', title: workdir ? crumbLabels(title, workdir).titleTip : named }, h('span', { class: `crumb-text${named ? '' : ' app-text'}` }, title), icon('chevron', 14));
    titleBtn.onclick = (e) => conversationMenu(pressed(e), this.id, title, summary?.pinned ?? false);
    const togglePin = async () => {
      await api.updateConversation({ id: this.id, pinned: !summary?.pinned });
      await refreshConversations();
    };
    const pin = h('button', { class: `icon-btn${summary?.pinned ? ' active' : ''}`, title: summary?.pinned ? 'Unpin' : 'Pin' }, icon('pin', 18));
    pin.onclick = () => void togglePin();
    // Token counts are for the curious: Settings → Show advanced options.
    const meter = showAdvanced.get() ? usageMeter(this.id, state.usage.get(this.id), c?.usage) : null;
    // The chat at a glance (Open WebUI's chat overview): every message you sent, where earlier
    // turns were summarized for the model, and a jump to each.
    const prompts = (c?.turns ?? []).filter((t) => t.role === 'user' && t.index >= 0);
    const showOutline = async (anchor: HTMLElement) => {
      if (!(await this.history.loadHistory()) || !this.conversation) return;
      const prompts = this.conversation.turns.filter((t) => t.role === 'user' && t.index >= 0);
      const cut = c?.compactedBefore ?? null;
      const items: HTMLElement[] = [];
      let marked = false;
      prompts.forEach((t, i) => {
        if (cut !== null && !marked && t.index >= cut) {
          marked = true;
          items.push(h('div', { class: 'menu-note muted' }, '↑ summarized for the model'));
        }
        const text = textOf(t.parts)
          .replace(/<attachment[\s\S]*?<\/attachment>/g, '')
          .replace(/<(?:artifact|chat) id="[^"]*"(?: title="[^"]*")?\s*\/>|<document library="[^"]*" id="[^"]*" title="[^"]*"\/>/g, '')
          .replace(/\s+/g, ' ')
          .trim();
        items.push(
          h(
            'button',
            {
              class: 'menu-item outline-item',
              on: {
                click: () => {
                  close();
                  scrollToTurn(t.index);
                },
              },
            },
            h('span', { class: 'outline-n' }, String(i + 1)),
            h('span', {}, text.length > 90 ? `${text.slice(0, 90)}…` : text || '(attachments)')
          )
        );
      });
      const close = popover(anchor, h('div', { class: 'menu outline-menu' }, h('div', { class: 'menu-heading' }, plural(prompts.length, { one: '{0} message', other: '{0} messages' })), items));
    };
    const outlineBtn = prompts.length > 2 ? h('button', { class: 'icon-btn', title: 'Outline of this chat', onclick: (e: Event) => void showOutline(pressed(e)) }, icon('list', 18)) : null;
    // Bookmarked messages of this chat, to jump to.
    const marks = summary?.bookmarks ?? [];
    const showBookmarks = (anchor: HTMLElement) => {
      const close = popover(
        anchor,
        h(
          'div',
          { class: 'menu bookmarks-menu' },
          h('div', { class: 'menu-heading' }, 'Bookmarks'),
          marks.map(([index, snippet]) =>
            h(
              'button',
              {
                class: 'menu-item rich',
                on: {
                  click: () => {
                    close();
                    void this.history.jumpTo(index, true).then((found) => {
                      if (!found) toast('That message is in another version of this chat.');
                    });
                  },
                },
              },
              icon('bookmark', 15),
              h('span', {}, snippet)
            )
          )
        )
      );
    };
    const marksBtn = marks.length
      ? h('button', { class: 'icon-btn', title: `Bookmarks (${marks.length})`, 'aria-label': `Bookmarks (${marks.length})` }, icon('bookmark', 18), h('span', { class: 'badge-count' }, String(marks.length)))
      : null;
    if (marksBtn) marksBtn.onclick = (e) => showBookmarks(pressed(e));
    const showShare = (anchor: HTMLElement) => {
      const item = (ic: string, label: string, hint: string, run: () => void) =>
        h(
          'button',
          {
            class: 'menu-item rich',
            on: {
              click: () => {
                close();
                run();
              },
            },
          },
          icon(ic, 17),
          h('span', {}, h('strong', {}, label), h('small', {}, hint))
        );
      const close = popover(
        anchor,
        h(
          'div',
          { class: 'menu' },
          item('link', 'Share a link', 'Anyone on your network with the link can open it', async () => {
            const shared = await this.sharePage();
            if (shared) void import('../canvas/share').then((s) => s.shareLink(shared.title, shared.page));
          }),
          item('globe', 'Share as web page', 'One file anyone can open in a browser', () => void this.shareAsPage()),
          item('download', 'Export as Markdown', 'The text, for notes and documents', () => void api.exportConversation(this.id).then((saved) => saved && toast('Chat exported.')))
        ),
        'below',
        { focus: true }
      );
    };
    const exportBtn = h('button', { class: 'icon-btn', title: 'Share or export' }, icon('share', 18));
    exportBtn.onclick = (e) => showShare(pressed(e));
    const outputsBtn = h('button', { class: 'icon-btn', title: 'Outputs: what this chat made', onclick: () => void openOutputsPanel(this.id) }, icon('outputs', 17));
    ['code-crumbs', 'code-actions'].forEach((name, i) => this.header.children[i]!.classList.toggle(name, Boolean(workdir)));
    if (workdir) {
      this.renderCodeHeader(workdir, title, titleBtn, {
        usage: meter ? () => void showContext(this.id) : null,
        outline: outlineBtn ? showOutline : null,
        bookmarks: marks.length ? showBookmarks : null,
        share: showShare,
        pin: togglePin,
        pinned: summary?.pinned ?? false,
      });
      return;
    }
    const agent = state.agents.find((a) => a.id === (summary?.agentId ?? c?.agentId));
    const crumbs = {
      agent: agent ? avatar(agent) : null,
      temporary: temporaryChats.has(this.id) ? h('span', { class: 'temp-badge' }, icon('wait', 14), 'Temporary') : null,
      project: project ? h('button', { class: 'crumb no-translate', title: project.name, onclick: () => openProject(project.id) }, projectIcon(project.icon, 15), h('span', { class: 'crumb-text' }, project.name)) : null,
      separator: project ? h('span', { class: 'crumb-sep' }, '/') : null,
      title: titleBtn,
    };
    const shown: Partial<Record<ReturnType<typeof visible<'header'>>[number], HTMLElement | null>> = { usage: meter, outline: outlineBtn, bookmarks: marksBtn, outputs: outputsBtn, pin, share: exportBtn };
    this.kept.update(crumbs, {
      // What the chat uses from its project, in both modes (R4's "O topo do chat diz o que está a usar").
      using: project ? this.usingButton(project, `${summary?.updatedAt ?? ''}:${c?.turns.length ?? 0}`) : null,
      screen: this.machineScreen.button(),
      width: columnWidthButton(), // Normal or full width, in both modes.
      // Simple mode keeps the title and Share (`simple-mode.ts`); a Code chat's header is `renderCodeHeader`.
      ...Object.fromEntries(visible('header', showAdvanced.get()).map((id) => [id, shown[id] ?? null])),
    });
  }

  /**
   * The "Using:" line of a project chat: what its next turn takes from the project (instructions,
   * decisions, notebook, other chats), asked again when the chat, the project, its decisions or
   * its notebook changes.
   * Choosing it shows the details.
   */
  private usingButton(project: Project, changedAt: string): HTMLElement | null {
    const key = JSON.stringify([project.id, project.instructions.length, project.shareMode, changedAt, state.notebooks.get(project.id) ?? 0, state.decisions.get(project.id) ?? 0]);
    if (key !== this.usedKey) {
      this.usedKey = key;
      void api
        .projectContext(project.id, this.id)
        .then((used) => {
          if (this.usedKey !== key) return;
          this.used = used;
          this.renderHeader();
        })
        .catch(() => undefined);
    }
    const used = this.used;
    const items = inUseItems(used);
    if (!used || !items.length) return null;
    const btn = h(
      'button',
      { type: 'button', class: 'context-in-use', title: 'What this chat uses from its project', 'aria-haspopup': 'menu' },
      icon('context', 15),
      h('span', { class: 'context-in-use-label' }, 'Using:'),
      items.flatMap((item, i) => [i ? h('span', { class: 'context-in-use-plus', 'aria-hidden': 'true' }, '+') : null, h('span', { class: 'context-in-use-item' }, item.label)])
    );
    btn.onclick = (e) => this.showUsing(pressed(e), project, used);
    return btn;
  }

  private showUsing(anchor: HTMLElement, project: Project, used: ContextInUse) {
    const item = (ic: string, label: string, hint: string, run: () => void, cls = '') =>
      h(
        'button',
        {
          class: `menu-item rich${cls}`,
          on: {
            click: () => {
              close();
              run();
            },
          },
        },
        icon(ic, 17),
        h('span', {}, h('strong', {}, label), hint ? h('small', {}, hint) : null)
      );
    const notebookAt = used.notebook ? dateTime(used.notebook) : '';
    const note = leftOutNote(used);
    const close = popover(
      anchor,
      h(
        'div',
        { class: 'menu context-in-use-menu' },
        h('div', { class: 'menu-heading' }, 'What this chat uses from its project'),
        used.instructions ? item('book', 'Project instructions', 'Open the project', () => openProject(project.id)) : null,
        used.decisions ? item('check', plural(used.decisions, { one: '{0} decision in force', other: '{0} decisions in force' }), 'Open the Decisions tab', () => openProject(project.id, 'decisions')) : null,
        used.notebook ? item('book', 'Notebook', `Updated on ${notebookAt}`, () => openProject(project.id, 'notebook')) : null,
        used.chats.length ? h('div', { class: 'menu-note muted' }, 'Summaries of other chats in the project') : null,
        used.chats.map((chat) =>
          h(
            'button',
            {
              class: 'menu-item',
              on: {
                click: () => {
                  close();
                  navigate({ kind: 'chat', id: chat.id });
                },
              },
            },
            icon('chat', 15),
            h('span', { class: 'no-translate' }, chat.title || 'New chat')
          )
        ),
        note ? h('div', { class: 'menu-note muted' }, note) : null,
        used.sharing === 'off' ? h('div', { class: 'menu-note muted' }, 'This project does not share its chats with each other.') : null,
        h('div', { class: 'menu-sep', role: 'separator' }),
        item('context', 'Context details', 'Everything this chat sends to the model', () => void showContext(this.id))
      ),
      'below',
      { focus: true }
    );
  }

  /**
   * A Code chat's header (`code-header.ts`): the folder and the title, each cut with an ellipsis
   * and whole in its tooltip, then Changes (n), Terminal and ⋯ with everything else.
   */
  private renderCodeHeader(
    workdir: string,
    title: string,
    titleBtn: HTMLElement,
    open: {
      usage: (() => void) | null;
      outline: ((anchor: HTMLElement) => void) | null;
      bookmarks: ((anchor: HTMLElement) => void) | null;
      share: (anchor: HTMLElement) => void;
      pin: () => Promise<void>;
      pinned: boolean;
    }
  ) {
    const labels = crumbLabels(title, workdir);
    if (this.changeCount === undefined) {
      this.changeCount = null;
      void loadChanges(this.id)
        .then((c) => (this.changeCount = c.git ? c.files.length : -1))
        .catch(() => (this.changeCount = -1))
        .then(() => this.renderHeader());
    }
    if (this.environment === undefined) {
      this.environment = null;
      void loadEnvironment(this.id).then((v) => {
        this.environment = v;
        if (v) this.renderHeader();
      });
    }
    const { bar, menu } = codeHeader(showAdvanced.get(), this.changeCount !== -1, Boolean(state.conversations.find((s) => s.id === this.id)?.codeTaskId));
    const more = h('button', { class: 'icon-btn', title: 'More', 'aria-haspopup': 'menu' }, icon('more', 18));
    const item = (ic: string, label: string, run: () => void) => h('button', { class: 'menu-item', on: { click: () => (close(), run()) } }, icon(ic, 16), h('span', {}, label));
    let close = () => {};
    this.runItems = this.environment
      ? environmentItems(this.id, this.environment, item, () => {
          // Started: follow it in the Terminal panel, and show what changed (Preparar goes).
          this.environment = undefined;
          this.renderHeader();
          openTerminal(this.id, labels.folder);
        })
      : [];
    more.onclick = (e) => {
      const anchor = pressed(e);
      const entries = menu.flatMap((id): HTMLElement[] => {
        switch (id) {
          case 'files':
            return [item('folder', 'Files', () => openFiles(this.id, labels.folder))];
          case 'points':
            return [item('clock', 'Restore points', () => void openFolderPoints(this.id, labels.folderTip))];
          case 'run': {
            const actions = [...this.runItems];
            if (state.codeTasks.some((task) => task.conversations.includes(this.id) && task.state === 'active')) {
              const request = 'Run the project checks and report the results.';
              const checks = item('check', 'Run checks', () => void send(translate(request) ?? request, this.id));
              checks.disabled = replyPending(this.id);
              actions.push(checks);
            }
            return actions.length ? [h('div', { class: 'menu-sep' }), ...actions, h('div', { class: 'menu-sep' })] : [];
          }
          case 'debug':
            return [item('tool', 'Debug', () => openDebug(this.id))];
          case 'usage':
            return open.usage ? [item('book', 'Usage and context', open.usage)] : [];
          case 'outline':
            return open.outline ? [item('list', 'Outline of this chat', () => open.outline?.(anchor))] : [];
          case 'bookmarks':
            return open.bookmarks ? [item('bookmark', 'Bookmarks', () => open.bookmarks?.(anchor))] : [];
          case 'outputs':
            return [item('outputs', 'Outputs: what this chat made', () => void openOutputsPanel(this.id))];
          case 'pin':
            return [item('pin', open.pinned ? 'Unpin' : 'Pin', () => void open.pin())];
          case 'share':
            return [item('share', 'Share or export', () => open.share(anchor))];
        }
      });
      close = popover(anchor, h('div', { class: 'menu code-header-menu' }, entries), 'below', { focus: true });
    };
    const controls = bar.map((id) => {
      switch (id) {
        case 'changes': {
          const n = this.changeCount;
          const btn = trigger({ icon: 'file', label: typeof n === 'number' && n > 0 ? `Changes (${n})` : 'Changes', title: 'Uncommitted changes in this folder', chevron: false, class: 'changes-btn' });
          btn.onclick = () =>
            openChanges(this.id, labels.folder, () => {
              // The folder is gone: count again, which hides Changes and Terminal.
              this.changeCount = undefined;
              this.renderHeader();
            });
          return btn;
        }
        case 'meter':
          return taskMeter((this.conversation?.turns.length ? state.conversations.find((s) => s.id === this.id)?.model : null) ?? state.model, state.usage.get(this.id)?.usage ?? this.conversation?.usage, () => void showContext(this.id));
        case 'terminal':
          return trigger({ icon: 'terminal', label: 'Terminal', title: 'Background commands in this folder', chevron: false, onClick: () => openTerminal(this.id, labels.folder) });
        case 'more':
          return more;
      }
    });
    const crumbs = {
      temporary: temporaryChats.has(this.id) ? h('span', { class: 'temp-badge' }, icon('wait', 14), 'Temporary') : null,
      folder: h('span', { class: 'crumb crumb-folder no-translate', title: labels.folderTip }, icon('terminal', 15), h('span', { class: 'crumb-text' }, labels.folder)),
      separator: h('span', { class: 'crumb-sep' }, '/'),
      title: titleBtn,
    };
    this.kept.update(crumbs, Object.fromEntries(bar.map((id, i) => [id, controls[i] ?? null])));
  }

  update() {
    // The reply started, or a send failed before it did: the notice under the last message follows.
    // So do the answers' rows and activity lines when "Show advanced options" was turned.
    if (this.conversation && this.history.needsRedraw) this.renderTranscript();
    this.renderHeader();
    const live = this.patchLive();
    if (live) void this.machineScreen.sync(); // A turn that starts the machine shows its screen.
    // Only this chat's approvals; another chat that waits gets a pointer, never its card.
    const approval = renderApprovals(this.id, true, true);
    const question = live?.question ? renderQuestion(this.id, live.question) : null;
    keepingCardFocus(this.overlay, () => arrange(this.overlay, [queueNotice(this.id), taskAgentLine(this.id), approvalPointer(this.id), approval, question]));
    composer.el.classList.toggle('hidden', Boolean(question));
    composer.renderBar();
    this.follow.redrawn();
  }

  /**
   * A streaming frame for the chats in `ids`: only the live reply and the plan beside it. The
   * header and the composer bar show nothing a streamed piece changes.
   */
  updateLive(ids: Set<string>) {
    if (!ids.has(this.id)) return;
    this.patchLive();
    this.follow.keep();
  }

  /** Brings the live reply and the plan panel up to date; returns the live turn, if any. */
  private patchLive() {
    const live = state.live.get(this.id);
    if (!live) {
      if (this.liveView) clear(this.liveSlot);
      this.liveView = null;
    } else {
      // A new turn (or one replayed from the backend) gets a view of its own.
      if (this.liveView?.turn !== live) {
        this.liveView = new LiveTurnView(this.id, live);
        clear(this.liveSlot, this.liveView.el);
      }
      this.liveView.update();
    }
    this.plan.update(live);
    return live;
  }

  private updateSticky() {
    const top = this.scroller.getBoundingClientRect().top;
    const prompts = [...this.transcript.querySelectorAll<HTMLElement>('.turn-user')];
    // The last prompt that has scrolled fully out of view, while its answer is still on screen.
    const passed = prompts.filter((p) => p.getBoundingClientRect().bottom <= top);
    const current = passed[passed.length - 1] ?? null;
    const next = current ? prompts[prompts.indexOf(current) + 1] : undefined;
    const answerVisible = !next || next.getBoundingClientRect().top > top;
    // The running reply's plan already stands above the text: one line there is enough.
    const planned = !next && this.plan.shown;
    const show = Boolean(current && answerVisible && !planned);
    this.sticky.classList.toggle('visible', show);
    if (show && current !== this.stickyTarget) {
      this.stickyTarget = current;
      // The message itself: not its file chips or the Show more button.
      const text = (current!.querySelector('.bubble-text') ?? current!.querySelector('.bubble'))?.textContent?.trim() ?? '';
      clear(this.sticky, h('span', { class: 'no-translate', dir: 'auto' }, text));
    }
  }

  /** The conversation as one self-contained page (`chat-page.ts`). */
  private async sharePage(): Promise<{ title: string; page: string } | null> {
    if (!(await this.history.loadHistory())) return null;
    const c = this.conversation;
    return c ? chatPage(c, this.header.querySelector('.crumb-title')?.textContent?.trim() || 'Chat') : null;
  }

  private async shareAsPage() {
    const shared = await this.sharePage();
    if (shared) await saveChatPage(shared);
  }

  /** The turn ended: the stored conversation replaces the live one. */
  async finished() {
    // The paced text shows its last words first (live-turn.ts `settle`).
    await this.liveView?.settle();
    return this.refresh(false);
  }

  /** The reply ended well: what it made is in view, unless the person scrolled away. */
  showMade() {
    this.follow.rest();
  }

  /** Redraws with something new under the last answer, in view unless the person scrolled away. */
  showAddedBelow() {
    this.renderTranscript();
    if (this.follow.atEnd) this.scrollToBottom(true, true);
    else this.follow.redrawn();
  }

  /** Reads the newest answer aloud, when auto-play is on. */
  readLatestAloud() {
    const last = this.conversation?.turns[this.conversation.turns.length - 1];
    if (last?.role === 'assistant' && this.conversation) autoPlay(textOf(last.parts), this.conversation.id);
  }

  /** `rest`: what the last reply made is still to be kept in view, should it come back to the chat. */
  private scrollToBottom(smooth: boolean, rest = false) {
    const turns = this.conversation?.turns ?? [];
    for (const turn of turns.slice(-15)) this.history.reveal(turn.index);
    requestAnimationFrame(() => this.follow.jump(smooth && turns.length <= 30 ? scrollBehavior() : 'auto', rest));
  }
}
