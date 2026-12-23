/**
 * A repository's task board (report 08 §5.4, §7 phase 5): its tasks in the columns of the shared
 * vocabulary (`core/work-state.ts`): Queued, Working, Needs you, To review, Completed, and
 * Interrupted when a task is there, each column's meaning in its tooltip, each card with its branch, badge, last activity, the
 * change count of its last run and its quick actions. The columns are the statuses the backend
 * works out (`chat://code-task`, kept in the state by `chat/code-status.ts`), so the board only
 * redraws when one changes: no polling, and no dragging, since a column is not the user's to set.
 * The arrow keys move between cards and Enter opens one (`repo-board-model.ts → moveFocus`).
 */
import type { CodeTask } from '../core/generated/ipc';
import { daysAgo, timeLabel } from '../core/clock';
import { plural } from '../core/plural';
import { navigate, state } from '../core/state';
import { notStarted } from '../core/work-state';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { projectIcon } from '../ui/project-icon';
import { repoLabel } from '../core/repo-label';
import { button, emptyState, iconButton, pageHeader } from '../ui/ui';
import { activityOf, badge, loadCodeTasks, mergeDetail, taskBadge } from '../chat/code-status';
import { confidentialTasks, needsYouTitle, taskConversation, WORK_LABEL, WORK_MEANING } from '../core/work-state';
import { newTask, startTask, taskActions } from '../chat/code-tasks';
import { openChanges } from '../chat/changes';
import { refreshConversations } from '../chat/send';
import { ciSummary } from '../chat/task-pr';
import { archivedCount, boardColumns, type Column, lastActivity, moveFocus, type Spot, visibleColumns } from './repo-board-model';
import { dateTime } from '../core/locale';

const EMPTY: Record<Column, string> = {
  queued: 'Nothing waiting to start.',
  working: 'Nothing running.',
  needsYou: 'Nothing needs your attention.',
  toReview: 'Nothing to review.',
  done: 'Nothing completed yet.',
  interrupted: 'Nothing interrupted.',
};

/** Loads the tasks again after an action; the board redraws from the state. */
async function reload() {
  await loadCodeTasks();
  await refreshConversations();
}

/** When the task last did something, short: the time today, else how many days ago. */
function activityLabel(at: number): string {
  if (!at) return '';
  const today = new Date().toDateString() === new Date(at).toDateString();
  return today ? timeLabel(at) : daysAgo(at);
}

export class RepoBoardPage {
  readonly el = h('div', { class: 'page repo-board-page' });
  readonly key: string;
  private showArchived = false;
  /** The task whose card is in the tab order (the last focused). */
  private current: string | null = null;
  private drawn = '';
  private cards: HTMLElement[][] = [];

  constructor(private repoId: string) {
    this.key = `board:${repoId}`;
    void loadCodeTasks();
    const target = state.view.kind === 'board' && state.view.taskId;
    if (target) {
      this.showArchived = state.codeTasks.some((t) => t.id === target && t.state === 'archived');
      this.current = target;
      requestAnimationFrame(() => this.focusCurrent());
    }
    this.update();
    // A project shortcut can open the board before the Code home has loaded its tasks.
    void loadCodeTasks();
  }

  /** What the board shows, to redraw only when it changes. */
  private signature(confidential: ReadonlySet<string>): string {
    const repo = state.repos.find((r) => r.id === this.repoId);
    const tasks = state.codeTasks.filter((t) => t.repoId === this.repoId);
    return JSON.stringify([repo, repo && repoLabel(repo, state.projects, state.repos), this.showArchived, tasks.map((t) => [t, state.taskStatus.get(t.id) ?? null, state.taskSeen.get(t.id) ?? 0, confidential.has(t.id)])]);
  }

  update() {
    const confidential = confidentialTasks(state.codeTasks, state.conversations);
    const signature = this.signature(confidential);
    if (signature === this.drawn) return;
    this.drawn = signature;
    const hadFocus = this.el.contains(document.activeElement);
    this.draw(confidential);
    if (hadFocus) this.focusCurrent();
  }

  private draw(confidential: ReadonlySet<string>) {
    const repo = state.repos.find((r) => r.id === this.repoId);
    if (!repo) {
      clear(this.el, emptyState('columns', 'This repository is not listed', 'It was removed from Cortex, or has not loaded yet.', button({ label: 'Open the Code home', onClick: () => navigate({ kind: 'home', code: true }) })));
      return;
    }
    const archived = archivedCount(repo.id, state.codeTasks);
    const toggle = button({
      size: 'sm',
      variant: 'subtle',
      icon: 'archive',
      label: archived ? plural(archived, { one: 'Show the archived task', other: 'Show the {0} archived tasks' }) : 'No archived tasks',
      disabled: archived === 0,
      onClick: () => {
        this.showArchived = !this.showArchived;
        this.update();
      },
    });
    toggle.setAttribute('aria-pressed', String(this.showArchived));
    const columns = boardColumns(repo.id, state.codeTasks, state.taskStatus, state.taskSeen, this.showArchived);
    // The card in the tab order: the last focused if it is still on the board, else the first.
    const shown = visibleColumns(columns);
    const all = shown.flatMap((c) => columns[c]);
    if (!all.some((t) => t.id === this.current)) this.current = all[0]?.id ?? null;
    this.cards = shown.map((c) => columns[c].map((task) => this.card(task, confidential.has(task.id))));
    const label = repoLabel(repo, state.projects, state.repos);
    const header = pageHeader(label.name, repo.defaultBranch ?? '', toggle, button({ variant: 'primary', icon: 'plus', label: 'New task', onClick: () => void newTask(repo, reload) }));
    header.querySelector('h1')?.setAttribute('title', repo.path);
    header.querySelector('h1')?.prepend(projectIcon(label.icon, 22), ' ');
    clear(
      this.el,
      header,
      h(
        'div',
        { class: 'repo-board' },
        shown.map((column, i) => {
          const id = `board-col-${column}`;
          const cards = this.cards[i] ?? [];
          const title = column === 'needsYou' ? needsYouTitle(cards.length) : WORK_MEANING[column];
          return h(
            'section',
            { class: `board-column ${column}` },
            h('h2', { class: 'board-column-head', id, title: WORK_MEANING[column] }, h('span', {}, WORK_LABEL[column]), h('span', { class: 'board-count', title }, String(cards.length))),
            h('div', { class: 'board-cards', role: 'list', 'aria-labelledby': id }, cards.length ? cards : h('p', { class: 'muted board-empty' }, EMPTY[column]))
          );
        })
      )
    );
    // The repository's name and path are the user's.
    this.el.querySelector('.page-header h1')?.classList.add('no-translate');
    this.el.querySelector('.page-header p')?.classList.add('no-translate');
  }

  private card(task: CodeTask, confidential: boolean): HTMLElement {
    const activity = activityOf(task, state.taskStatus);
    const chat = taskConversation(task, activity);
    const title = confidential ? 'A confidential chat' : task.title;
    const b = badge(activity, task);
    const at = lastActivity(task, state.taskSeen);
    // A run that changed nothing shows no count: "0 files" says less than nothing.
    const changes = task.lastRun?.changes?.files ? task.lastRun.changes : null;
    const open = () => chat && navigate({ kind: 'chat', id: chat });
    const changesBtn = button({
      size: 'sm',
      variant: 'subtle',
      icon: 'file',
      label: 'Changes',
      disabled: !chat || task.state !== 'active',
      onClick: () => chat && openChanges(chat, title, () => void reload()),
    });
    const card = h(
      'div',
      {
        class: `board-card${task.state === 'active' ? '' : ` ${task.state}`}`,
        role: 'listitem',
        tabindex: task.id === this.current ? '0' : '-1',
        'aria-label': `${title}. Status: ${b.label}`,
        'data-task-id': task.id,
        on: {
          click: (e: Event) => {
            if (!(e.target as Element).closest('button')) open();
          },
          keydown: (e: Event) => this.onKey(e as KeyboardEvent, task, open),
          focus: () => {
            this.current = task.id;
          },
        },
      },
      h('div', { class: `board-card-title${confidential ? '' : ' no-translate'}`, title }, title),
      confidential ? null : h('div', { class: 'board-card-branch no-translate', title: task.branch }, icon('branch', 13), h('span', {}, task.branch)),
      task.merged ? h('div', { class: 'board-card-branch no-translate' }, mergeDetail(task.merged)) : task.pr && !task.closed ? prLine(task) : null,
      // The persisted merge remains reviewable after worktree cleanup, offline.
      task.merged && state.view.kind === 'board' && state.view.reviewMerge && state.view.taskId === task.id
        ? h(
            'div',
            { class: 'board-merge' },
            h('strong', {}, 'Merged'),
            confidential ? null : h('div', { class: 'no-translate' }, `${task.branch} → ${task.merged.into}`),
            h('time', {}, dateTime(task.merged.at)),
            h('code', { class: 'no-translate' }, task.merged.result ?? task.merged.commit)
          )
        : null,
      h(
        'div',
        { class: 'board-card-meta muted' },
        taskBadge(task),
        at ? h('span', { class: 'board-card-time', title: dateTime(at) }, icon('clock', 13), activityLabel(at)) : null,
        changes
          ? h(
              'span',
              { class: 'board-card-changes', title: 'Changed since the task began, when its last run ended' },
              plural(changes.files, { one: 'One file', other: '{0} files' }),
              h('span', { class: 'board-add' }, `+${changes.additions}`),
              h('span', { class: 'board-del' }, `−${changes.deletions}`)
            )
          : null
      ),
      activity.kind === 'needsYou' && activity.reason === 'limit' ? h('div', { class: 'board-card-meta muted' }, b.title) : null,
      h(
        'div',
        { class: 'board-card-actions' },
        task.state === 'active' && notStarted(activity, task) ? button({ size: 'sm', icon: 'play', label: 'Start', onClick: () => void startTask(task) }) : null,
        iconButton({ icon: 'chat', title: 'Open the chat', size: 'sm', onClick: open }),
        changesBtn,
        taskActions(task, reload)
      )
    );
    return card;
  }

  private spotOf(taskId: string): Spot | null {
    for (const [col, cards] of this.cards.entries()) {
      const row = cards.findIndex((c) => c.dataset.taskId === taskId);
      if (row >= 0) return { col, row };
    }
    return null;
  }

  private onKey(e: KeyboardEvent, task: CodeTask, open: () => void) {
    // Keys pressed on a card's own buttons are theirs.
    if (e.target !== e.currentTarget) return;
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      open();
      return;
    }
    const at = this.spotOf(task.id);
    if (!at) return;
    // Right to left, the first column is on the right: the arrows follow what the user sees.
    const rtl = getComputedStyle(this.el).direction === 'rtl';
    const key = rtl && e.key === 'ArrowLeft' ? 'ArrowRight' : rtl && e.key === 'ArrowRight' ? 'ArrowLeft' : e.key;
    const to = moveFocus(
      this.cards.map((c) => c.length),
      at,
      key
    );
    if (!to) return;
    e.preventDefault();
    const next = this.cards[to.col]?.[to.row];
    if (next) this.focusCard(next);
  }

  private focusCard(card: HTMLElement) {
    for (const c of this.cards.flat()) c.tabIndex = c === card ? 0 : -1;
    this.current = card.dataset.taskId ?? null;
    card.focus();
  }

  /** After a redraw, the focus goes back to the card of the task that had it. */
  private focusCurrent() {
    const card = this.cards.flat().find((c) => c.dataset.taskId === this.current);
    if (card) card.focus();
  }
}

/** A task's pull request under its title: its number and what its checks say. */
function prLine(task: CodeTask): HTMLElement | null {
  const pr = task.pr;
  if (!pr) return null;
  const ci = ciSummary(pr);
  return h('div', { class: `board-card-pr ${ci.tone}` }, icon('branch', 13), h('span', { class: 'no-translate' }, `#${pr.number}`), h('span', {}, ci.text));
}
