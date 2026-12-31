/**
 * A coding session's changes: the files touched and their diffs, uncommitted or (in a code task's
 * worktree) everything its branch committed, line comments for the agent on them (`review-diff.ts`),
 * the task's deliverables and copying one into the worktree (`deliverables.ts`), and archiving the
 * task when the work is done.
 */
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { modal, promptText, toast } from '../ui/overlay';
import { ownerOf, projectLabel } from '../core/project-owners';
import { state } from '../core/state';
import { button, iconButton, modalHeader } from '../ui/ui';
import { choice, flag } from '../core/prefs';
import { invoke, attempted } from '../core/call';
import { CODE_FAILURES } from './code-failures';
import { agreed, askWhere } from './push-to';
import { failureCard } from '../ui/failure';
import { overlapGroups } from './review-comments';
import { repoLabel } from '../core/repo-label';
import { translate, sentence } from '../core/i18n';
import type { ChangesMode, CodeTask, TaskCheck } from '../core/generated/ipc';
import { reviewBar, reviewDiff, reviewStore } from './review-diff';
import { commitReceipt } from './code-status';
import { archiveTask } from './code-tasks';
import { checkSection } from './attempt-check';
import { externalModel } from './task-agent';
import { commitDraft, taskPrBar } from './task-pr';
import { listPoints, pointsList, revertFile, revertHunk, revertTarget } from './checkpoints';
import { deliverablesButton } from './deliverables';
import { htmlCard, previewHtml } from '../canvas/html-preview';
import { openArtifact } from '../canvas/artifact-panel';
import { plural } from '../core/plural';
import { activity } from '../ui/activity';
import { formatNumber } from '../core/locale';

/** Unified or Split, remembered for next time. */
const diffLayout = choice('cortex.diffLayout', ['unified', 'split'] as const, 'unified');
const authorExplained = flag('cortex.localAuthorExplained', false);

export interface ChangedFile {
  path: string;
  status: 'modified' | 'added' | 'deleted' | 'renamed' | 'untracked';
  additions: number;
  deletions: number;
  /** The path before a rename. */
  from?: string;
  /** A submodule: the panel shows where it points and offers no revert. */
  submodule?: boolean;
}

export interface Changes {
  revision?: string | null;
  dirty: boolean;
  hasCommits: boolean;
  localAuthor: boolean;
  backgroundRunning?: boolean;
  git: boolean;
  branch: string | null;
  files: ChangedFile[];
  diff: string;
  truncated: boolean;
  /** New files that tools made (bytecode, test caches, installed packages), left out of `files`. */
  generated: string[];
  /** The chat's code task, while its worktree is there. */
  task: CodeTask | null;
  /** The repository's other active tasks that changed a file this task changed too. */
  overlaps?: TaskOverlap[];
  /** The task's own tests, as the app ran them. */
  check?: TaskCheck | null;
}

/** Another task of the same repository and the files both changed (`code/overlaps.rs`). */
export interface TaskOverlap {
  taskId: string;
  title: string;
  files: string[];
}

/**
 * A line per group of tasks that changed the same files: merging both will need a look, but
 * nothing is blocked; each task keeps its own branch (change `parallel-work-clarity`).
 */
export function overlapNote(overlaps: readonly TaskOverlap[]): HTMLElement | null {
  if (!overlaps.length) return null;
  return h(
    'div',
    { class: 'changes-overlap', role: 'note' },
    overlapGroups(overlaps).map((o) =>
      h(
        'p',
        {},
        icon('info', 14),
        h(
          'span',
          {},
          plural(o.files.length, { one: 'This task and “{1}” changed the same file: {2}.', other: 'This task and “{1}” changed the same {0} files: {2}.' }, o.title, o.files.slice(0, 3).join(', ') + (o.files.length > 3 ? '…' : ''))
        )
      )
    )
  );
}

export const loadChanges = (conversationId: string, mode: ChangesMode = 'uncommitted', checkpoint: number | null = null) => invoke<Changes>('chat_code_changes', { conversationId, mode, checkpoint });

/** Unified diff lines, colored: additions, removals, hunk headers and context. */
export function diffLines(lines: string[], path = ''): HTMLElement {
  return h(
    'div',
    { class: 'diff' },
    lines.map((line) => {
      const kind = line.startsWith('@@') ? 'hunk' : line.startsWith('+') ? 'add' : line.startsWith('-') ? 'del' : 'ctx';
      return h('div', { class: `diff-line ${kind}`, 'data-syntax': kind === 'hunk' ? undefined : path, 'data-prefix': 1 }, line || ' ');
    })
  );
}

/**
 * Side by side: the old file on the left, the new on the right, removals paired with the
 * additions that replace them (Vibe's "Split" view).
 */
export function splitDiffLines(lines: string[]): HTMLElement {
  const rows: [string | null, string | null, string][] = [];
  let removed: string[] = [];
  let added: string[] = [];
  const flush = () => {
    for (let i = 0; i < Math.max(removed.length, added.length); i++) rows.push([removed[i] ?? null, added[i] ?? null, 'change']);
    removed = [];
    added = [];
  };
  for (const line of lines) {
    if (line.startsWith('@@')) {
      flush();
      rows.push([line, line, 'hunk']);
    } else if (line.startsWith('-')) removed.push(line.slice(1));
    else if (line.startsWith('+')) added.push(line.slice(1));
    else {
      flush();
      rows.push([line.slice(1), line.slice(1), 'ctx']);
    }
  }
  flush();
  const cell = (text: string | null, kind: string, side: 'del' | 'add') => h('div', { class: `split-cell ${text === null ? 'empty' : kind === 'change' ? side : kind}` }, text ?? '');
  return h(
    'div',
    { class: 'diff split' },
    rows.map(([left, right, kind]) => h('div', { class: 'split-row' }, cell(left, kind, 'del'), cell(right, kind, 'add')))
  );
}

/** The diff of each file, keyed by its path, from `git diff` output. */
function splitDiff(diff: string): Map<string, string[]> {
  const out = new Map<string, string[]>();
  let current: string[] | null = null;
  for (const line of diff.split('\n')) {
    const header = line.match(/^diff --git a\/(.+?) b\/(.+)$/);
    if (header) {
      current = [];
      out.set(header[2]!, current);
      continue;
    }
    if (!current || /^(index |--- |\+\+\+ |similarity |rename |new file mode|deleted file mode|old mode|new mode|Binary files )/.test(line)) continue;
    current.push(line);
  }
  return out;
}

const STATUS_LETTER: Record<ChangedFile['status'], string> = { modified: 'M', added: 'A', deleted: 'D', renamed: 'R', untracked: 'U' };
/** A file's status as the review names it, in words the page translates. */
const STATUS_LABEL: Record<ChangedFile['status'], string> = { modified: 'Modified', added: 'Added', deleted: 'Deleted', renamed: 'Renamed', untracked: 'New file' };

/** The files tools made, as one line that opens on their list; nothing when there are none. */
function generatedNote(paths: string[]): HTMLElement | null {
  if (!paths.length) return null;
  return h(
    'details',
    { class: 'muted diff-note diff-generated' },
    h('summary', {}, plural(paths.length, { one: '{0} generated file ignored', other: '{0} generated files ignored' })),
    h('p', {}, 'Build and test output is excluded from review and saving.'),
    h('ul', {}, ...paths.slice(0, 200).map((p) => h('li', {}, h('code', {}, p))))
  );
}

/**
 * One file's diff in the review: a new file whole, as additions only (U2-13), without "Revert
 * hunk", which has no committed side to go back to; "Revert file" deletes it.
 */
function fileDiff(f: ChangedFile, lines: string[] | undefined, target: Parameters<typeof reviewDiff>[0]): HTMLElement {
  if (f.status === 'untracked') {
    return lines?.length ? reviewDiff({ ...target, revertHunk: undefined }, f.path, lines) : h('p', { class: 'muted diff-note' }, 'New file, not yet tracked by git: binary or too large to show.');
  }
  if (lines?.length) return reviewDiff(target, f.path, lines);
  return h('p', { class: 'muted diff-note' }, f.from ? 'Same content.' : 'Binary file or no textual changes.');
}

/**
 * The Changes panel; `onRemoved` runs after the user archived the chat's task (and removed its
 * worktree) from it. `select` opens it on that file's uncommitted change (a copy just made).
 */
export function openChanges(conversationId: string, folder: string, onRemoved?: () => void, select?: string) {
  void modal((close) => {
    // Line comments waiting for the agent; sending them closes the panel to show the reply.
    const bar = reviewBar(conversationId, close);
    const list = h('div', { class: 'changes-files' });
    const view = h('div', { class: 'changes-diff' }, h('div', { class: 'status-line' }, activity('loading'), 'Reading changes'));
    // Other tasks that changed the same files, said once above the diff.
    const receipt = h('div', { role: 'status' });
    const overlapSlot = h('div', { class: 'changes-overlap-slot' });
    const title = h('span', { class: 'muted no-translate' }, folder);
    const hint = h('small', { class: 'muted', hidden: true }, 'Click a line number to add a comment.');
    const refresh = iconButton({ icon: 'retry', title: 'Refresh' });
    // Unified or Split, as in Vibe's diff viewer; remembered for next time.
    let layout = diffLayout.get();
    let rerender = () => {};
    const unified = h('button', { class: `seg${layout === 'unified' ? ' active' : ''}` }, 'Unified');
    const split = h('button', { class: `seg${layout === 'split' ? ' active' : ''}` }, 'Split');
    const setLayout = (next: 'unified' | 'split') => {
      layout = next;
      unified.classList.toggle('active', next === 'unified');
      split.classList.toggle('active', next === 'split');
      diffLayout.set(next);
      rerender();
    };
    unified.addEventListener('click', () => setLayout('unified'));
    split.addEventListener('click', () => setLayout('split'));
    const layoutSwitch = h('div', { class: 'segmented' }, unified, split);
    // In a worktree: what is not committed yet, or all the branch committed since its base. Each
    // opening starts with unsaved edits when present, otherwise the committed work.
    let mode: ChangesMode = 'uncommitted';
    let task: CodeTask | null = null;
    const uncommittedSeg = h('button', { class: 'seg active' }, 'Uncommitted');
    const branchSeg = h('button', { class: 'seg', title: 'Everything this branch committed since it started' }, 'Branch');
    const pointsSeg = h('button', { class: 'seg', title: 'Points to go back to, made before each turn in which the agent edits files' }, 'Restore points');
    const modeSwitch = h('div', { class: 'segmented', hidden: true }, uncommittedSeg, branchSeg, pointsSeg);
    // The restore point whose diff "Restore points" shows; the newest when none was chosen.
    let point: number | null = null;
    const setMode = (next: ChangesMode) => {
      mode = next;
      uncommittedSeg.classList.toggle('active', next === 'uncommitted');
      branchSeg.classList.toggle('active', next === 'branch');
      pointsSeg.classList.toggle('active', next === 'checkpoint');
      void load();
    };
    uncommittedSeg.addEventListener('click', () => setMode('uncommitted'));
    branchSeg.addEventListener('click', () => setMode('branch'));
    pointsSeg.addEventListener('click', () => setMode('checkpoint'));
    const removeBtn = h(
      'button',
      { class: 'btn btn-danger btn-sm', hidden: true, title: "Delete this task's worktree; its branch and commits stay in the repository, and restoring the task brings the folder back" },
      icon('archive', 14),
      'Archive task'
    );
    removeBtn.addEventListener('click', () => void archive());
    // The task's deliverables: opening one shows it beside the chat; a copy shows here at once.
    const deliverables = deliverablesButton(conversationId, {
      open: (item) => {
        close();
        void openArtifact(item.id).then((ok) => ok || toast('This artifact could not be opened.', 'error'));
      },
      copied: (path) => {
        select = path;
        setMode('uncommitted');
      },
    });
    deliverables.el.hidden = true;
    const reviewer = h('select', { class: 'input small', 'aria-label': 'Reviewer', hidden: true });
    reviewer.addEventListener('change', async () => {
      const agent = state.agents.find((a) => a.id === reviewer.value);
      reviewer.value = '';
      const source = task;
      const revision = reviewed;
      if (!source || !revision || !agent) return;
      const p = ownerOf('repoIds', source.repoId);
      if (!p?.agentIds.includes(agent.id)) return;
      const { delegate } = await import('../pages/project-delegate');
      if (reviewed !== revision || task !== source) return;
      await delegate(p, agent, 'Review the changes', undefined, { task: source, revision });
    });
    let reviewed: string | null = null;
    let revision = 0;
    let edited: string | undefined;
    const load = async (committed?: string) => {
      const request = ++revision;
      reviewed = null;
      reviewer.hidden = true;
      clear(prBar);
      clear(receipt);
      // "Restore points": the task's points on the left, the diff since the chosen one on the right.
      let points: HTMLElement | null = null;
      if (mode === 'checkpoint') {
        const all = await listPoints(conversationId).catch(() => []);
        if (request !== revision) return;
        if (!all.some((p) => p.n === point)) point = all[0]?.n ?? null;
        points = pointsList({
          conversationId,
          points: all,
          selected: point,
          onSelect: (n) => {
            point = n;
            void load();
          },
          onChanged: () => {
            point = null;
            void load();
          },
        });
        if (point === null) {
          clear(list, points);
          clear(view, h('div', { class: 'empty-state' }, icon('clock', 22), h('p', { class: 'muted' }, 'Choose a restore point to see what changed since then.')));
          return;
        }
      }
      let changes: Changes;
      try {
        changes = await loadChanges(conversationId, mode, mode === 'checkpoint' ? point : null);
        if (request !== revision) return;
        if ((request === 1 || committed) && mode === 'uncommitted' && changes.task && !changes.dirty && changes.hasCommits) {
          mode = 'branch';
          uncommittedSeg.classList.remove('active');
          branchSeg.classList.add('active');
          changes = await loadChanges(conversationId, mode);
          if (request !== revision) return;
        }
      } catch (e) {
        if (request !== revision) return;
        rerender = () => {};
        pullRequest.hidden = true;
        prBar.hidden = true;
        clear(overlapSlot);
        clear(list, points);
        clear(
          view,
          failureCard(CODE_FAILURES.readChanges, e, () => void load())
        );
        return;
      }
      prBar.hidden = false;
      pullRequest.hidden = !!changes.task;
      task = changes.task;
      if (task && mode === 'branch' && changes.branch === task.branch && !changes.truncated) reviewed = changes.revision ?? null;
      if (committed) {
        const { summary, suggestBranch } = commitReceipt(committed, task);
        const next = suggestBranch ? h('button', { class: 'btn btn-secondary btn-sm', on: { click: () => setMode('branch') } }, 'View branch') : null;
        clear(receipt, h('div', { class: 'commit-receipt' }, icon('check', 16), h('span', {}, sentence('Committed {0}', h('bdi', { class: 'no-translate' }, summary))), next));
      }
      clear(
        overlapSlot,
        task && changes.check ? checkSection(task.id, changes.check, !!(task.agent ?? externalModel(state.model)), () => void load()) : null,
        changes.backgroundRunning ? h('p', { class: 'muted diff-note' }, 'Background commands are still running; they stop when you commit.') : null,
        overlapNote(changes.overlaps ?? [])
      );
      modeSwitch.hidden = removeBtn.hidden = deliverables.el.hidden = !task;
      const draft = commitDraft(task?.title, changes.files[0]?.path);
      const message = h('input', { class: 'input small no-translate', placeholder: 'Commit message', value: edited ?? draft });
      message.addEventListener('input', () => (edited = message.value));
      const commit = button({ size: 'sm', label: 'Save changes', icon: 'check' });
      const save = async () => {
        if (request !== revision || commit.disabled) return;
        if (mode !== 'uncommitted') return setMode('uncommitted');
        commit.disabled = true;
        try {
          const line = await invoke<string>('chat_code_commit', { conversationId, message: message.value.trim() || draft });
          edited = undefined;
          void load(line);
        } catch (e) {
          commit.disabled = false;
          if (request === revision)
            clear(
              receipt,
              failureCard(CODE_FAILURES.commit, e, () => void save())
            );
        }
      };
      commit.addEventListener('click', save);
      const updateReview = () => {
        const comments = reviewStore.list(conversationId).length > 0;
        commit.classList.toggle('btn-primary', !comments);
        commit.classList.toggle('btn-secondary', comments);
        if (!task) return void loadPr();
        if (mode === 'checkpoint') return;
        const summary = h(
          'span',
          { class: 'review-summary' },
          icon('file', 14),
          `All files (${changes.files.length})`,
          stat(
            changes.files.reduce((a, f) => a + f.additions, 0),
            changes.files.reduce((a, f) => a + f.deletions, 0)
          )
        );
        clear(
          prBar,
          taskPrBar(
            task,
            (removed) => {
              close();
              if (removed) onRemoved?.();
            },
            { ...changes, reviewed, comments, summary, retry: () => void load(), save: mode === 'branch' ? commit : null }
          )
        );
      };
      updateReview();
      if (changes.localAuthor && (changes.dirty || changes.hasCommits) && !authorExplained.get()) {
        receipt.append(h('p', { class: 'muted diff-note' }, 'Git has no author set. Cortex will use its own name without changing your settings.'));
        authorExplained.set(true);
      }
      if (task) void deliverables.reload();
      hint.hidden = mode === 'checkpoint' || !changes.files.length;
      title.textContent = !changes.branch ? folder : mode === 'branch' && task ? `${folder} · ${changes.branch} · since ${task.baseCommit.slice(0, 7)}` : `${folder} · ${changes.branch}`;
      if (task) {
        const repo = state.repos.find((r) => r.id === task?.repoId);
        const conversation = state.conversations.find((c) => c.id === conversationId);
        const origin = conversation?.runStart?.attribution;
        const owner = ownerOf('repoIds', task.repoId);
        const project = origin ? state.projects.find((p) => p.id === origin.projectId) : owner;
        const name = conversation?.confidential ? (translate('Confidential chat') ?? 'Confidential chat') : task.title;
        const branch = changes.revision ? `${task.branch} · ${changes.revision.slice(0, 12)}` : task.branch;
        title.textContent = [project ? projectLabel(project) : (translate('No project') ?? 'No project'), repo && repoLabel(repo, state.projects, state.repos).name, name, branch].filter(Boolean).join(' → ');
        title.title = title.textContent;
        if (reviewed && project && project === owner && changes.diff && !changes.truncated) {
          const roles = state.agents.filter((a) => project.agentIds.includes(a.id));
          clear(
            reviewer,
            h('option', { value: '' }, 'Reviewer'),
            roles.map((a) => h('option', { value: a.id }, a.name))
          );
          reviewer.hidden = !roles.length;
        }
      }
      if (!changes.git) {
        clear(list);
        clear(view, h('div', { class: 'empty-state' }, h('p', { class: 'muted' }, 'This folder is not a git repository, so there are no changes to compare.')));
        return;
      }
      if (!changes.files.length) {
        clear(list, points);
        clear(
          view,
          h(
            'div',
            { class: 'empty-state' },
            icon('check', 22),
            h('p', { class: 'muted' }, mode === 'branch' ? 'No commits on this branch yet.' : mode === 'checkpoint' ? 'Nothing changed since this restore point.' : 'No uncommitted changes.'),
            generatedNote(changes.generated)
          )
        );
        return;
      }
      // Reverting needs a task: its points and its worktree. Then the panel loads again.
      const to = task ? revertTarget(mode, point) : null;
      const reverted = (done: boolean) => {
        if (done) void load();
      };
      const revertFileButton = ({ path, submodule }: ChangedFile) => {
        // Reverting writes files, which a submodule is not.
        if (!to || submodule) return null;
        const b = h('button', { type: 'button', class: 'btn btn-ghost btn-sm', title: 'Put this file back as it was on the left side of the diff' }, icon('undo', 12), 'Revert file');
        b.addEventListener('click', async () => reverted(await revertFile(conversationId, path, to)));
        return b;
      };
      const diffs = splitDiff(changes.diff);
      let current: { file: ChangedFile | null; row: HTMLElement | null } = { file: null, row: null };
      const show = (file: ChangedFile | null, row: HTMLElement | null) => {
        current = { file, row };
        // Only the file rows: the restore point picked in that mode stays marked.
        list.querySelectorAll('.chg-row.active').forEach((el) => el.classList.remove('active'));
        row?.classList.add('active');
        const files = file ? [file] : changes.files;
        const target = (path: string, submodule = false) => ({
          conversationId,
          mode,
          layout,
          onChange: () => {
            bar.update();
            updateReview();
          },
          // Comments are kept for the two modes R3.7 covers; a point's diff has none.
          comments: mode !== 'checkpoint',
          revertHunk: to && !submodule ? async (hunk: string[]) => reverted(await revertHunk(conversationId, path, to, hunk)) : undefined,
        });
        // Comments on files that left this mode's diff stay visible (and are still sent).
        const gone = file
          ? []
          : [
              ...new Set(
                reviewStore
                  .list(conversationId)
                  .filter((c) => c.mode === mode && !changes.files.some((f) => f.path === c.path))
                  .map((c) => c.path)
              ),
            ];
        clear(
          view,
          files.map((f) =>
            h(
              'section',
              { class: 'diff-file' },
              h('div', { class: 'diff-file-head' }, icon('file', 14), h('strong', {}, f.path), h('span', { class: `chg-status ${f.status}` }, STATUS_LABEL[f.status]), h('span', { class: 'spacer' }), revertFileButton(f)),
              f.from ? h('p', { class: 'muted diff-note' }, `Renamed from ${f.from}.`) : null,
              fileDiff(f, diffs.get(f.path), target(f.path, f.submodule))
            )
          ),
          gone.map((path) => h('section', { class: 'diff-file' }, h('div', { class: 'diff-file-head' }, icon('file', 14), h('strong', {}, path)), reviewDiff(target(path), path, null))),
          file ? null : generatedNote(changes.generated),
          changes.truncated && !file ? h('p', { class: 'muted diff-note' }, 'The diff is long; showing the beginning.') : null
        );
      };
      rerender = () => show(current.file, current.row);
      const all = h(
        'button',
        { class: 'chg-row all active' },
        h('span', { class: 'grow' }, `All files (${changes.files.length})`),
        stat(
          changes.files.reduce((a, f) => a + f.additions, 0),
          changes.files.reduce((a, f) => a + f.deletions, 0)
        )
      );
      all.addEventListener('click', () => show(null, all));
      if (points) {
        clear(list, points);
        show(null, null);
        return;
      }
      const rows = changes.files.map((f) => {
        const row = h('button', { class: 'chg-row', title: f.path }, h('span', { class: `chg-letter ${f.status}` }, STATUS_LETTER[f.status]), h('span', { class: 'chg-path' }, f.path), stat(f.additions, f.deletions));
        row.addEventListener('click', () => show(f, row));
        return row;
      });
      clear(
        list,
        // Committed work has nothing left to commit.
        mode === 'uncommitted' ? h('div', { class: 'commit-box' }, message, commit) : null,
        all,
        rows
      );
      // The file a copy just wrote is shown once, on its own.
      const at = mode === 'uncommitted' && select ? changes.files.findIndex((f) => f.path === select) : -1;
      const [file, row] = [changes.files[at], rows[at]];
      select = undefined;
      if (file && row) {
        all.classList.remove('active');
        show(file, row);
        row.scrollIntoView({ block: 'nearest' });
      } else show(null, all);
    };
    refresh.addEventListener('click', () => void load());
    // Archiving asks first; work that exists nowhere else gets a second, explicit warning.
    const archive = async () => {
      if (!task) return;
      removeBtn.setAttribute('disabled', '');
      try {
        if (!(await archiveTask(task))) return;
        close();
        onRemoved?.();
      } finally {
        removeBtn.removeAttribute('disabled');
      }
    };
    // A task's own PR bar (R3.8): its PR, CI, merge and cleanup. Other Code chats keep the
    // branch's PR as gh or glab reports it, and the button below.
    // Push the session's branch and open a pull request: gh or glab when installed, else the host's page.
    const pullRequest = h('button', { class: 'btn btn-secondary btn-sm' }, icon('share', 14), 'Pull request');
    pullRequest.addEventListener('click', async () => {
      const title = await promptText('Pull request title', '', 'What these changes do', 'Push and open pull request');
      if (!title) return;
      const ask = (now: string[], again: boolean) => askWhere('Push and open pull request?', ['The branch and its commits go to the remote origin:'], now, again);
      pullRequest.setAttribute('disabled', '');
      try {
        const work = (to: string[] | null) => invoke<{ branch: string; url: string | null; via: string }>('chat_code_pull_request', { conversationId, title, to });
        const pr = await attempted(agreed(work, ask), CODE_FAILURES.openPullRequest);
        if (!pr) return;
        if (pr.url) window.open(pr.url, '_blank', 'noopener');
        toast(
          pr.via === 'gh' || pr.via === 'cli'
            ? `Pull request opened from ${pr.branch}.`
            : pr.via === 'browser'
              ? `Pushed ${pr.branch}; finish the pull request in your browser.`
              : `Pushed ${pr.branch}. This host has no known pull request page, so open it there.`
        );
        void load();
        setTimeout(() => void loadPr(), 1500);
      } catch {
        // Already shown.
      } finally {
        pullRequest.removeAttribute('disabled');
      }
    });
    // The branch's pull request, its review and CI checks (gh or glab), refreshed with the rest.
    const prBar = h('div', { class: 'pr-bar' });
    type Pr = { number: number; title: string; url: string; state: string; review: string; checks: { name: string; state: string; url: string }[] };
    const loadPr = async () => {
      const pr = await invoke<Pr | null>('chat_code_pr_status', { conversationId }).catch(() => null);
      if (!pr) return void clear(prBar);
      const count = (s: string) => pr.checks.filter((c) => c.state === s).length;
      const summary = pr.checks.length ? (count('failed') ? `${count('failed')} failing` : count('running') + count('pending') ? `${count('running') + count('pending')} running` : `${count('passed')} passing`) : 'no checks';
      clear(
        prBar,
        h('a', { class: 'pr-link', href: pr.url, target: '_blank', rel: 'noopener noreferrer' }, icon('share', 14), `#${pr.number} ${pr.title}`),
        h('span', { class: `pr-state ${pr.state}` }, pr.state),
        pr.review ? h('span', { class: `pr-review ${pr.review.replace(/\s/g, '-')}` }, pr.review) : null,
        h(
          'details',
          { class: 'pr-checks' },
          h('summary', { class: count('failed') ? 'failed' : count('running') + count('pending') ? 'running' : 'passed' }, summary),
          pr.checks.map((c) => h('a', { class: `pr-check ${c.state}`, href: c.url || pr.url, target: '_blank', rel: 'noopener noreferrer' }, h('span', { class: 'dot' }), c.name, h('small', { class: 'muted' }, c.state)))
        )
      );
    };
    refresh.addEventListener('click', () => {
      if (!task) void loadPr();
    });
    void load();
    return h(
      'div',
      { class: 'changes-modal' },
      modalHeader(h('div', { class: 'modal-title' }, h('h2', {}, 'Changes'), title), close, { actions: [modeSwitch, layoutSwitch, pullRequest, removeBtn, refresh] }),
      // The task's deliverables, then its pull request, on one line under the header.
      h('div', { class: 'changes-bar' }, deliverables.el, reviewer, prBar, hint),
      bar.el,
      receipt,
      overlapSlot,
      h('div', { class: 'changes-body' }, list, view)
    );
  }, true);
}

function stat(additions: number, deletions: number): HTMLElement {
  return h('span', { class: 'chg-stat' }, h('span', { class: 'plus' }, `+${additions}`), h('span', { class: 'minus' }, `−${deletions}`));
}

/** The session folder's files: filter by name, read one with line numbers (Vibe's Files panel). */
export function openFiles(conversationId: string, folder: string) {
  void modal((close) => {
    const filter = h('input', { class: 'input small', placeholder: 'Filter files' });
    const list = h('div', { class: 'changes-files' }, h('div', { class: 'status-line' }, activity('loading'), 'Listing files'));
    const view = h('div', { class: 'changes-diff' }, h('div', { class: 'empty-state' }, h('p', { class: 'muted' }, 'Choose a file.')));
    let all: string[] = [];
    const open = async (path: string, row: HTMLElement) => {
      list.querySelectorAll('.active').forEach((el) => el.classList.remove('active'));
      row.classList.add('active');
      try {
        const text = await invoke<string>('chat_code_read_file', { conversationId, path });
        const lines = text.split('\n');
        clear(
          view,
          /\.html?$/i.test(path)
            ? htmlCard(path, () => {
                close();
                previewHtml(text, path);
              })
            : null,
          h('div', { class: 'diff-file-head' }, icon('file', 14), h('strong', {}, path), h('span', { class: 'muted' }, plural(lines.length, { one: '{0} line', other: '{0} lines' }))),
          h(
            'div',
            { class: 'file-view' },
            lines.map((line, i) => h('div', { class: 'file-line' }, h('span', { class: 'line-no' }, String(i + 1)), h('span', { 'data-syntax': path }, line || ' ')))
          )
        );
      } catch (e) {
        clear(view, h('p', { class: 'muted diff-note' }, String(e)));
      }
    };
    const render = () => {
      const q = filter.value.toLowerCase().trim();
      const shown = all.filter((f) => !q || f.toLowerCase().includes(q)).slice(0, 500);
      clear(
        list,
        shown.map((path) => {
          const slash = path.lastIndexOf('/');
          const row = h('button', { class: 'chg-row', title: path }, icon('file', 14), h('span', { class: 'chg-path' }, h('strong', {}, path.slice(slash + 1)), slash > 0 ? h('small', { class: 'muted' }, path.slice(0, slash)) : null));
          row.addEventListener('click', () => void open(path, row));
          return row;
        }),
        shown.length ? null : h('p', { class: 'muted diff-note' }, 'No matching files.')
      );
    };
    filter.addEventListener('input', render);
    void invoke<[string[], boolean]>('chat_code_files', { conversationId })
      .then(([files, truncated]) => {
        all = files;
        render();
        if (truncated) list.append(h('p', { class: 'muted diff-note' }, 'Showing the first 5,000 files.'));
      })
      .catch((e) => clear(list, h('p', { class: 'muted diff-note' }, String(e))));
    setTimeout(() => filter.focus());
    return h('div', { class: 'changes-modal' }, modalHeader(h('div', { class: 'modal-title' }, h('h2', {}, 'Files'), h('span', { class: 'muted' }, folder)), close, { actions: [filter] }), h('div', { class: 'changes-body' }, list, view));
  }, true);
}

/** The Debug panel of a coding session: what the model is working from, message by message. */
export function openDebug(conversationId: string) {
  void modal((close) => {
    const body = h('div', { class: 'debug-body' }, h('div', { class: 'status-line' }, activity('loading'), 'Reading the chat'));
    void invoke<{
      id: string;
      model: string | null;
      workdir: string | null;
      agentId: string | null;
      usage: { inputTokens: number; outputTokens: number; cost: number; contextTokens: number };
      summary: { text: string; upto: number } | null;
      messages: Record<string, unknown>[];
    }>('chat_debug', { id: conversationId })
      .then((d) => {
        const kindOf = (m: Record<string, unknown>): string => {
          const content = (m.content as Record<string, unknown>[] | undefined) ?? [];
          const kinds = [...new Set(content.map((c) => String(c.type ?? 'text')))];
          return kinds.join(', ') || 'text';
        };
        const raw = JSON.stringify(d.messages, null, 2);
        const copy = h('button', { class: 'btn btn-secondary btn-sm' }, icon('copy', 14), 'Copy history as JSON');
        copy.addEventListener('click', () => {
          void navigator.clipboard.writeText(raw);
          toast('History copied.');
        });
        const fact = (k: string, v: string) => h('div', { class: 'debug-fact' }, h('span', { class: 'muted' }, k), h('code', {}, v));
        clear(
          body,
          h(
            'div',
            { class: 'debug-facts' },
            fact('Chat', d.id),
            fact('Model', d.model ?? "the composer's"),
            fact('Folder', d.workdir ?? 'none'),
            fact('Agent', d.agentId ?? 'none'),
            fact('Tokens', `${formatNumber(d.usage.inputTokens)} in · ${formatNumber(d.usage.outputTokens)} out · ${formatNumber(d.usage.contextTokens)} in the last request`),
            fact('Messages', `${d.messages.length} (${(raw.length / 1024).toFixed(0)} KB)`)
          ),
          d.summary ? h('details', { class: 'debug-msg' }, h('summary', {}, sentence('{0} replaces messages 1–{1}', h('strong', {}, 'Summary'), String(d.summary.upto))), h('pre', { class: 'step-pre' }, d.summary.text)) : null,
          h(
            'div',
            { class: 'debug-list' },
            d.messages.map((m, i) => {
              const json = JSON.stringify(m, null, 2);
              return h(
                'details',
                { class: 'debug-msg' },
                h(
                  'summary',
                  {},
                  h('span', { class: 'muted' }, `${i + 1}.`),
                  h('strong', {}, String(m.role ?? '?')),
                  h('span', { class: 'muted' }, kindOf(m)),
                  h('span', { class: 'spacer' }),
                  h('span', { class: 'muted' }, `${(json.length / 1024).toFixed(1)} KB`)
                ),
                h('pre', { class: 'step-pre' }, json.length > 20000 ? `${json.slice(0, 20000)}\n…` : json)
              );
            })
          ),
          h('div', { class: 'card-actions' }, copy)
        );
      })
      .catch((e) => clear(body, h('p', { class: 'muted' }, String(e))));
    return h('div', { class: 'changes-modal debug-modal' }, modalHeader(h('div', { class: 'modal-title' }, h('h2', {}, 'Debug'), h('span', { class: 'muted' }, 'what the model works from')), close), body);
  }, true);
}
