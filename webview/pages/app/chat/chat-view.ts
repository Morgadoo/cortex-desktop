/** The conversation view: its transcript, live turn, usage meter and side panel. */
import { avatar } from '../ui/agent-avatar';
import { openOutputsPanel } from '../canvas/outputs';
import { enableAskAboutSelection } from '../canvas/canvas';
import { closePanel, setPanelHost } from '../canvas/side-panel';
import { closePanelOnEsc } from './stop-on-esc';
import { escapeHtml } from '../core/format';
import { loadChanges, openChanges, openFiles, openDebug } from './changes';
import { openTerminal } from './terminal';
import { environmentItems, loadEnvironment } from './task-environment';
import type { TaskEnvironmentView } from '../core/generated/ipc';
import { call, invoke, shown } from '../core/call';
import { followUpRow } from './turn-end';
import { conversationMenu } from './conversation-menu';
import { chatUsage } from './usage';
import { planOf, renderChecklist, textOf } from './transcript';
import { renderUserTurn } from './user-turn';
import { bookmarked, renderAssistantTurn, renderUnanswered, scrollToTurn, sourcesOf, versionSwitcher } from './turn-actions';
import { autoPlay } from './speech';
import { LiveTurnView } from './live-turn';
import { FollowBottom } from './follow-bottom';
import { HistoryWindow, matchTurn, readBack } from './history-window';
import { turnFor } from './chat-citations';
import { settledTurns } from './live-overlap';
import { pendingUser, refreshConversations, send, temporaryChats } from './send';
import { translate } from '../core/i18n';
import { userParts } from './composer/composer';
import { composer } from './composer/current';
import { approvalPointer, renderApprovals, renderQuestion } from './approvals';
import { queueNotice } from './code-status';
import { taskAgentLine } from './task-agent';
import { taskMeter } from './task-meter';
import { avatarHue } from './home-view';
import { api, type ChatEvent, type ContextInUse, type Conversation, type Part, type Project, type UsageTotals } from '../core/api';
import { inUseItems, leftOutNote } from '../core/context-in-use';
import { plural } from '../core/plural';
import { actionFor } from '../core/shortcuts';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { projectIcon } from '../ui/project-icon';
import { markdown } from '../ui/markdown';
import { modal, popover, toast } from '../ui/overlay';
import { applyEvent, changed, navigate, replyPending, state } from '../core/state';
import { openProject } from '../core/project-page';
import { hostOf } from '../ui/favicon';
import { trigger } from '../ui/ui';
import { showContext } from './chat-settings';
import { showAdvanced, showDisclaimer } from '../core/prefs';
import { visible } from './simple-mode';
import { codeHeader, crumbLabels } from './code-header';
import { columnWidthButton } from './column-width';
import { scrollBehavior } from '../ui/motion';
import { ChatMachineScreen } from './machine-screen';
import { askAbout } from './ask-about';

export class ChatView {
  readonly el = h('div', { class: 'chat' });
  readonly key: string;
  private conversation: Conversation | null = null;
  private header = h('header', { class: 'chat-header' });
  /** The agent's computer, live beside the steps, for an agent with one (`agent-computer-ux`). */
  private machineScreen = new ChatMachineScreen(
    this.id,
    () => this.el.offsetParent !== null,
    () => this.conversation?.agentId
  );
  private scroller = h('div', { class: 'chat-scroll' });
  private history = new HistoryWindow(this.scroller);
  private loading?: Promise<boolean>;
  private generation = 0;
  readonly ready: Promise<Conversation | undefined>;
  private transcript = h('div', { class: 'transcript' });
  private liveSlot = h('div', {});
  private overlay = h('div', { class: 'composer-overlay' });
  private bottom = h('div', { class: 'chat-bottom' });
  private jump = h('button', { class: 'jump-btn', title: 'Scroll to bottom' }, icon('arrowDown', 18));
  /** The prompt of the part being read, pinned at the top once it scrolls away (Vibe's sticky prompt). */
  private sticky = h('button', { class: 'sticky-prompt' });
  private stickyTarget: HTMLElement | null = null;
  private planPanel = h('details', { class: 'plan-panel', open: true });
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
  private planKey = '';
  /** Whether a reply was on its way when the transcript was last drawn (it hides the "no answer" notice). */
  private drawnPending = false;
  /** The mode ("Show advanced options") the transcript was last drawn in. */
  private drawnAdvanced = showAdvanced.get();
  /** What the chat uses from its project (the "Using:" line), and what it was asked for. */
  private used: ContextInUse | null = null;
  private usedKey = '';
  constructor(private id: string) {
    this.key = `chat:${id}`;
    // Which chat the turns belong to, for opening a citation at a message (turn-actions.ts).
    this.transcript.dataset.chat = id;
    this.scroller.append(h('div', { class: 'chat-column' }, this.transcript, this.liveSlot));
    this.sticky.addEventListener('click', () => this.stickyTarget?.scrollIntoView({ behavior: scrollBehavior(), block: 'start' }));
    this.scroller.addEventListener('scroll', () => {
      this.history.update();
      this.updateSticky();
      const first = this.conversation?.turns[0]?.index;
      if (first && this.conversation?.older && this.scroller.scrollTop < 500 && !this.loading) void this.loadHistory((c) => c.turns[0]!.index < first);
    });
    // Ctrl+O folds or unfolds every activity group at once.
    this.el.addEventListener('keydown', (e) => {
      if (actionFor(e) === 'toggleSteps') {
        e.preventDefault();
        const groups = [...this.transcript.querySelectorAll<HTMLDetailsElement>('details.activity'), ...this.liveSlot.querySelectorAll<HTMLDetailsElement>('details.activity')];
        const open = groups.some((g) => !g.open);
        groups.forEach((g) => (g.open = open));
      }
    });
    this.follow = new FollowBottom(this.scroller, (distance) => this.jump.classList.toggle('visible', distance > 300));
    this.jump.addEventListener('click', () => this.scrollToBottom(true));
    enableAskAboutSelection(this.scroller, (quote, artifactId) => void askAbout(quote, artifactId));
    // Coding sessions read like Vibe Code: "Send a message".
    composer.attach(id, state.conversations.find((c) => c.id === id)?.workdir ? 'Send a message' : 'Type / for quick access');
    this.bottom.append(this.jump, this.overlay, composer.el);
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
        usage: { inputTokens: 0, outputTokens: 0, cost: 0, estimatedCost: 0, contextTokens: 0, cachedTokens: 0 },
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
    if (scroll) this.follow.jump('auto');
    void this.machineScreen.sync();
    return saved;
  }

  addOptimistic(text: string, images: { mediaType: string; data: string }[] = []) {
    this.conversation?.turns.push({ role: 'user', parts: userParts(text, images), index: -1, time: new Date().toISOString(), rating: 0 });
    this.renderTranscript();
    this.scrollToBottom(true);
  }

  private async loadHistory(reached: (c: Conversation) => boolean = () => false): Promise<boolean> {
    while (this.loading) if (!(await this.loading)) return false;
    const c = this.conversation;
    if (!c) return false;
    if (!c.older || reached(c)) return true;
    this.loading = this.prepend(c, reached)
      .catch(() => false)
      .finally(() => {
        this.loading = undefined;
      });
    return this.loading;
  }

  private async prepend(c: Conversation, reached: (c: Conversation) => boolean, retry = true): Promise<boolean> {
    // Stage pages separately: an interrupted search must not advance the displayed cursor.
    const staged = { ...c, turns: [...c.turns] };
    const same = await readBack(
      staged,
      (before) => api.historyPage(this.id, before),
      () => !this.el.isConnected || this.conversation !== c || reached(staged)
    );
    if (this.conversation !== c || !this.el.isConnected) return false;
    if (!same) {
      const fresh = retry && (await this.refresh(false));
      return fresh ? this.prepend(fresh, reached, false) : false;
    }
    c.turns = staged.turns.slice(0, (c.older ?? 0) - (staged.older ?? 0)).concat(c.turns);
    c.older = staged.older;
    this.renderTranscript(true);
    return true;
  }

  async expandHistory() {
    await this.ready;
    if (!(await this.loadHistory())) return false;
    const anchor = this.history.anchor();
    this.history.expanded = true;
    for (const turn of this.conversation!.turns) this.history.reveal(turn.index);
    this.history.restore(anchor);
    return true;
  }

  collapseHistory() {
    this.history.expanded = false;
    this.history.update();
  }

  reveal(index: number) {
    return this.history.reveal(index);
  }

  async jumpTo(index: number, exact = false) {
    await this.ready;
    if (!(await this.loadHistory((c) => c.turns[0]!.index <= index))) return false;
    const turns = this.conversation!.turns;
    const target = exact
      ? index
      : (turnFor(
          index,
          turns.map((t) => t.index)
        ) ?? turns[turns.length - 1]?.index);
    return target !== undefined && this.el.isConnected && scrollToTurn(target);
  }

  private lastFind = { query: '', index: -1 };

  async find(query: string, global = false) {
    await this.ready;
    if (!(await this.loadHistory())) return;
    const turns = this.conversation!.turns;
    const after = this.lastFind.query === query && !global ? this.lastFind.index : -1;
    const index = matchTurn(turns, query, after) ?? matchTurn(turns, query) ?? (global ? matchTurn(turns, query.split(/\s+/)[0]!) : undefined);
    if (index === undefined) {
      if (!global) toast('Nothing found.');
      return;
    }
    this.lastFind = { query, index };
    if (this.el.isConnected) scrollToTurn(index);
  }

  findDialog() {
    void modal((close) => {
      const input = h('input', { class: 'input', type: 'search', value: this.lastFind.query, 'aria-label': 'Search' });
      const submit = () => {
        const query = input.value.trim();
        if (!query) return;
        close();
        void this.find(query);
      };
      input.addEventListener('keydown', (e) => {
        if (e.key === 'Enter') {
          e.preventDefault();
          submit();
        }
      });
      return h('div', { class: 'dialog-small' }, h('h2', {}, 'Search'), input, h('div', { class: 'dialog-actions' }, h('button', { class: 'btn btn-primary', on: { click: submit } }, 'Search')));
    });
  }

  renderTranscript(reuse = false) {
    this.changeCount = undefined;
    this.environment = undefined;
    const c = this.conversation;
    if (!c) return;
    // A message just sent counts as answered: its turn is about to start.
    const running = replyPending(this.id);
    this.drawnPending = running;
    this.drawnAdvanced = showAdvanced.get();
    // Read while the turn ran, the stored copy also has the steps the live view draws.
    const turns = settledTurns(c.turns, c.running && state.live.has(this.id));
    const last = turns.length - 1;
    const divider = c.compactedBefore;
    const anchor = this.history.anchor();
    const focus = anchor ? turns.findIndex((t) => t.index === anchor.index) : -1;
    const rows = this.history.render(
      turns,
      (i) => {
        const turn = turns[i]!;
        const previous = turns[i - 1];
        const v = c.versions.find(
          (b) => (turn.role === 'user' && b.kind === 'prompt' && turn.index === b.from) || (turn.role === 'assistant' && b.kind === 'answer' && previous?.role === 'user' && (previous.index === b.from || previous.index + 1 === b.from))
        );
        const branch = v ? versionSwitcher(c.id, v) : null;
        return turn.role === 'user' ? renderUserTurn(turn, c.id, branch) : renderAssistantTurn(c, turn, i === last, running, branch);
      },
      focus < 0 ? last : focus,
      reuse
    );
    if (divider != null && (!c.older || turns[0]!.index <= divider)) {
      const at = turns.findIndex((t) => t.role === 'user' && t.index >= divider);
      if (at >= 0) rows.splice(at, 0, h('div', { class: 'compaction-divider' }, h('span', {}, icon('book', 14), 'Earlier messages are summarized for the model')));
    }
    if (reuse) {
      // Do not detach existing turns: preserve selection, editors and embedded content.
      this.transcript.querySelector('.compaction-divider')?.remove();
      for (let i = rows.length - 1; i >= 0; i--) {
        const row = rows[i]!;
        if (!row.parentElement) this.transcript.insertBefore(row, rows[i + 1] ?? this.transcript.firstChild);
      }
    } else {
      clear(this.transcript, rows, renderUnanswered(c, running), !running && turns[last]?.role === 'assistant' && !c.interrupted ? followUpRow(c.id) : null);
    }
    this.history.restore(anchor);
    if (anchor) this.history.update();
  }

  private renderHeader() {
    const c = this.conversation;
    const summary = state.conversations.find((s) => s.id === this.id);
    const title = summary?.title || c?.title || 'New chat';
    const project = state.projects.find((p) => p.id === (summary ? summary.projectId : c?.projectId));
    const workdir = summary?.workdir ?? c?.workdir;
    const titleBtn = h('button', { class: 'crumb-title', title: workdir ? crumbLabels(title, workdir).titleTip : undefined }, h('span', { class: 'crumb-text' }, title), icon('chevron', 14));
    titleBtn.addEventListener('click', () => conversationMenu(titleBtn, this.id, title, summary?.pinned ?? false));
    const togglePin = async () => {
      await api.updateConversation({ id: this.id, pinned: !summary?.pinned });
      await refreshConversations();
    };
    const pin = h('button', { class: `icon-btn${summary?.pinned ? ' active' : ''}`, title: summary?.pinned ? 'Unpin' : 'Pin' }, icon('pin', 18));
    pin.addEventListener('click', () => void togglePin());
    // Token counts are for the curious: Settings → Show advanced options.
    const meter = showAdvanced.get() ? usageMeter(this.id, state.usage.get(this.id), c?.usage) : null;
    // The chat at a glance (Open WebUI's chat overview): every message you sent, where earlier
    // turns were summarized for the model, and a jump to each.
    const prompts = (c?.turns ?? []).filter((t) => t.role === 'user' && t.index >= 0);
    const showOutline = async (anchor: HTMLElement) => {
      if (!(await this.loadHistory()) || !this.conversation) return;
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
          .replace(/<(?:artifact|chat) id="[^"]*"(?: title="[^"]*")?\s*\/>/g, '')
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
    const outlineBtn = prompts.length > 2 ? h('button', { class: 'icon-btn', title: 'Outline of this chat' }, icon('list', 18)) : null;
    outlineBtn?.addEventListener('click', () => showOutline(outlineBtn));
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
                    void this.jumpTo(index, true).then((found) => {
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
    marksBtn?.addEventListener('click', () => showBookmarks(marksBtn));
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
    exportBtn.addEventListener('click', () => showShare(exportBtn));
    const outputsBtn = h('button', { class: 'icon-btn', title: 'Outputs: what this chat made', on: { click: () => void openOutputsPanel(this.id) } }, icon('outputs', 17));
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
    clear(
      this.header,
      h(
        'div',
        { class: 'crumbs' },
        ...state.agents.filter((a) => a.id === (summary?.agentId ?? c?.agentId)).map((a) => avatar(a)),
        temporaryChats.has(this.id) ? h('span', { class: 'temp-badge' }, icon('wait', 14), 'Temporary') : null,
        project ? h('button', { class: 'crumb', on: { click: () => openProject(project.id) } }, projectIcon(project.icon, 15), project.name) : null,
        project ? h('span', { class: 'crumb-sep' }, '/') : null,
        titleBtn
      ),
      h(
        'div',
        { class: 'header-actions' },
        // What the chat uses from its project, in both modes (R4's "O topo do chat diz o que está a usar").
        project ? this.usingButton(project, `${summary?.updatedAt ?? ''}:${c?.turns.length ?? 0}`) : null,
        this.machineScreen.button(),
        columnWidthButton(), // Normal or full width, in both modes.
        // Simple mode keeps the title and Share (`simple-mode.ts`); a Code chat's header is `renderCodeHeader`.
        visible('header', showAdvanced.get()).flatMap((id) => {
          switch (id) {
            case 'title':
            case 'code':
            case 'debug':
              return [];
            case 'usage':
              return [meter];
            case 'outline':
              return [outlineBtn];
            case 'bookmarks':
              return [marksBtn];
            case 'outputs':
              return [outputsBtn];
            case 'pin':
              return [pin];
            case 'share':
              return [exportBtn];
          }
        })
      )
    );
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
      { type: 'button', class: 'context-in-use', 'aria-haspopup': 'menu' },
      icon('context', 15),
      h('span', { class: 'context-in-use-label' }, 'Using:'),
      items.flatMap((item, i) => [i ? h('span', { class: 'context-in-use-plus', 'aria-hidden': 'true' }, '+') : null, h('span', { class: 'context-in-use-item' }, item.label)])
    );
    btn.addEventListener('click', () => this.showUsing(btn, project, used));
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
    const notebookAt = used.notebook ? new Date(used.notebook).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' }) : '';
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
    more.addEventListener('click', () => {
      const entries = menu.flatMap((id): HTMLElement[] => {
        switch (id) {
          case 'files':
            return [item('folder', 'Files', () => openFiles(this.id, labels.folder))];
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
            return open.outline ? [item('list', 'Outline of this chat', () => open.outline?.(more))] : [];
          case 'bookmarks':
            return open.bookmarks ? [item('bookmark', 'Bookmarks', () => open.bookmarks?.(more))] : [];
          case 'outputs':
            return [item('outputs', 'Outputs: what this chat made', () => void openOutputsPanel(this.id))];
          case 'pin':
            return [item('pin', open.pinned ? 'Unpin' : 'Pin', () => void open.pin())];
          case 'share':
            return [item('share', 'Share or export', () => open.share(more))];
        }
      });
      close = popover(more, h('div', { class: 'menu code-header-menu' }, entries), 'below', { focus: true });
    });
    const controls = bar.map((id) => {
      switch (id) {
        case 'changes': {
          const n = this.changeCount;
          const btn = trigger({ icon: 'file', label: typeof n === 'number' && n > 0 ? `Changes (${n})` : 'Changes', title: 'Uncommitted changes in this folder', chevron: false, class: 'changes-btn' });
          btn.addEventListener('click', () =>
            openChanges(this.id, labels.folder, () => {
              // The folder is gone: count again, which hides Changes and Terminal.
              this.changeCount = undefined;
              this.renderHeader();
            })
          );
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
    clear(
      this.header,
      h(
        'div',
        { class: 'crumbs code-crumbs' },
        temporaryChats.has(this.id) ? h('span', { class: 'temp-badge' }, icon('wait', 14), 'Temporary') : null,
        h('span', { class: 'crumb crumb-folder no-translate', title: labels.folderTip }, icon('terminal', 15), h('span', { class: 'crumb-text' }, labels.folder)),
        h('span', { class: 'crumb-sep' }, '/'),
        titleBtn
      ),
      h('div', { class: 'header-actions code-actions' }, controls)
    );
  }

  update() {
    // The reply started, or a send failed before it did: the notice under the last message follows.
    // So do the answers' rows and activity lines when "Show advanced options" was turned.
    if (this.conversation && (replyPending(this.id) !== this.drawnPending || showAdvanced.get() !== this.drawnAdvanced)) this.renderTranscript();
    this.renderHeader();
    const live = this.patchLive();
    if (live) void this.machineScreen.sync(); // A turn that starts the machine shows its screen.
    // Only this chat's approvals; another chat that waits gets a pointer, never its card.
    const approval = renderApprovals(this.id);
    const question = live?.question ? renderQuestion(this.id, live.question) : null;
    clear(this.overlay, queueNotice(this.id), taskAgentLine(this.id), approvalPointer(this.id), approval, question);
    composer.el.classList.toggle('hidden', Boolean(question));
    composer.renderBar();
    this.follow.keep();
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
    // Keep the plan above the transcript without changing the conversation width.
    const plan = live ? [...live.parts].reverse().find((p): p is Extract<Part, { kind: 'tool' }> => p.kind === 'tool' && p.name === 'update_plan') : undefined;
    const showPlan = Boolean(plan && !live?.error);
    const planKey = showPlan && plan ? `${plan.callId}:${JSON.stringify(plan.arguments)}` : '';
    if (planKey !== this.planKey) {
      this.planKey = planKey;
      clear(this.planPanel, showPlan && plan ? [h('summary', { class: 'plan-head' }, 'Plan'), renderChecklist(planOf(plan))] : null);
      this.planPanel.classList.toggle('visible', showPlan);
    }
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
    const show = Boolean(current && answerVisible);
    this.sticky.classList.toggle('visible', show);
    if (show && current !== this.stickyTarget) {
      this.stickyTarget = current;
      // The message itself: not its file chips or the Show more button.
      const text = (current!.querySelector('.bubble-text') ?? current!.querySelector('.bubble'))?.textContent?.trim() ?? '';
      clear(this.sticky, h('span', { class: 'no-translate', dir: 'auto' }, text));
    }
  }

  /**
   * The conversation as one self-contained web page: what was asked and answered, rendered,
   * with code, citations and sources, readable in light or dark, loading nothing from elsewhere.
   */
  /** The conversation as one self-contained page. */
  private async sharePage(): Promise<{ title: string; page: string } | null> {
    if (!(await this.loadHistory())) return null;
    const c = this.conversation;
    if (!c) return null;
    const title = this.header.querySelector('.crumb-title')?.textContent?.trim() || 'Conversation';
    const body = document.createElement('div');
    for (const turn of c.turns) {
      if (turn.role === 'user') {
        body.append(h('section', { class: 'you' }, h('div', { class: 'who' }, 'You'), h('div', { class: 'bubble', dir: 'auto' }, textOf(turn.parts))));
        continue;
      }
      const answer = h('div', { class: 'markdown' });
      for (const part of turn.parts) if (part.kind === 'text') answer.append(markdown(part.text));
      // Frames, buttons and hover-only bits do not travel; links and text do.
      answer.querySelectorAll('iframe, button, .code-head, .preview-head, script, .cite-icon, .site-icon').forEach((el) => el.remove());
      const sources = sourcesOf(turn.parts).filter((s) => s.cited);
      body.append(
        h(
          'section',
          { class: 'assistant' },
          h('div', { class: 'who' }, 'Assistant'),
          answer,
          sources.length
            ? h(
                'div',
                { class: 'sources' },
                h('strong', {}, 'Sources'),
                h(
                  'ol',
                  {},
                  sources.map((s) => h('li', {}, h('a', { href: s.url }, s.title), ` · ${hostOf(s.url)}`))
                )
              )
            : null
        )
      );
    }
    const esc = escapeHtml;
    const page = `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:; style-src 'unsafe-inline'">
<title>${esc(title)}</title>
<style>
:root { --bg: #fff; --fg: #1d1d1f; --muted: #6b6b70; --card: #f3f3f5; --border: #e3e3e6; --accent: #0f766e; color-scheme: light dark; }
@media (prefers-color-scheme: dark) { :root { --bg: #1e1e20; --fg: #ececee; --muted: #9a9aa0; --card: #2a2a2d; --border: #38383c; --accent: #5eead4; } }
body { margin: 0; background: var(--bg); color: var(--fg); font: 16px/1.6 system-ui, -apple-system, "Segoe UI", sans-serif; }
main { max-width: 780px; margin: 0 auto; padding: 32px 16px 64px; }
h1.title { font-size: 1.5rem; margin: 0 0 4px; } .meta { color: var(--muted); font-size: .85rem; margin-bottom: 28px; }
section { margin: 0 0 28px; } .who { font-size: .75rem; font-weight: 700; text-transform: uppercase; letter-spacing: .04em; color: var(--muted); margin-bottom: 6px; }
.you .bubble { background: var(--card); border-radius: 14px; padding: 10px 14px; white-space: pre-wrap; }
a { color: var(--accent); } pre { background: var(--card); border: 1px solid var(--border); border-radius: 10px; padding: 12px; overflow-x: auto; font-size: .85rem; }
code { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; } :not(pre) > code { background: var(--card); border-radius: 4px; padding: 1px 4px; }
table { border-collapse: collapse; } th, td { border: 1px solid var(--border); padding: 4px 8px; } img { max-width: 100%; border-radius: 8px; }
.sources { font-size: .85rem; color: var(--muted); border-top: 1px solid var(--border); margin-top: 12px; padding-top: 8px; } .sources ol { margin: 4px 0 0; padding-left: 20px; }
details > summary { display: none; } .footer { color: var(--muted); font-size: .8rem; margin-top: 40px; }
</style></head><body><main>
<h1 class="title">${esc(title)}</h1><div class="meta">Shared from Cortex · ${new Date().toLocaleDateString(undefined, { year: 'numeric', month: 'long', day: 'numeric' })}</div>
${body.innerHTML}
<div class="footer">AI answers can contain mistakes. Check important information.</div>
</main></body></html>`;
    return { title, page };
  }

  private async shareAsPage() {
    const shared = await this.sharePage();
    if (!shared) return;
    const { title, page } = shared;
    await call<boolean>('chat_save_shared_page', { title, html: page }).then((ok) => {
      if (ok) toast('Saved as a web page. Send the file to share the chat.');
    }, shown);
  }

  /** The turn ended: the stored conversation replaces the live one. */
  async finished() {
    // The paced text shows its last words first (live-turn.ts `settle`).
    await this.liveView?.settle();
    return this.refresh(false);
  }

  /** Redraws with something new under the last answer, keeping it in view if the bottom was. */
  showAddedBelow() {
    const distance = this.scroller.scrollHeight - this.scroller.scrollTop - this.scroller.clientHeight;
    this.renderTranscript();
    if (distance < 160) this.scrollToBottom(true);
  }

  /** Reads the newest answer aloud, when auto-play is on. */
  readLatestAloud() {
    const last = this.conversation?.turns[this.conversation.turns.length - 1];
    if (last?.role === 'assistant') autoPlay(textOf(last.parts));
  }

  private scrollToBottom(smooth: boolean) {
    const turns = this.conversation?.turns ?? [];
    for (const turn of turns.slice(-15)) this.history.reveal(turn.index);
    requestAnimationFrame(() => this.follow.jump(smooth && turns.length <= 30 ? scrollBehavior() : 'auto'));
  }
}

/** Tokens, cost and how full the model's window is, for the conversation header. */
function usageMeter(id: string, live: { usage: UsageTotals; window: number } | undefined, stored: UsageTotals | undefined): HTMLElement | null {
  const usage = live?.usage ?? stored;
  if (!usage || !(usage.inputTokens || usage.outputTokens)) return null;
  const pct = live?.window ? Math.min(100, Math.round((usage.contextTokens / live.window) * 100)) : null;
  const { label, cost } = chatUsage(usage);
  return h(
    'button',
    { class: 'usage-meter', title: 'Usage and context', on: { click: () => void showContext(id) } },
    pct !== null ? h('span', { class: 'ring', style: { '--pct': String(pct) } }) : null,
    h('span', {}, label),
    cost ? h('span', { class: 'no-translate' }, cost) : null
  );
}
