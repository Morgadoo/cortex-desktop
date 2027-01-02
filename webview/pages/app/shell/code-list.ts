/**
 * The Código pillar's sidebar list (report 08 §5.4): each repository a header that folds, with
 * its count of active tasks; under it each task with its status badge in the shared vocabulary
 * (`core/work-state.ts`: Na fila with its place, A trabalhar, Precisa de ti, Para rever,
 * Concluída, Interrompida) and its full name on hover; archived tasks behind a row of their own; and
 * the Code chats that belong to no task under "No repository". The statuses come from the
 * backend (`chat_task_states`, then `chat://code-task` as they change); nothing here polls.
 */
import { activityOf, groupCodeList, taskBadge, type RepoGroup } from '../chat/code-status';
import type { CodeTask } from '../core/generated/ipc';
import { grouped, listScope, matchesScope, projectLabel } from '../core/project-owners';
import { plural } from '../core/plural';
import { activeTasksTitle, confidentialTasks, taskConversation } from '../core/work-state';
import { json } from '../core/prefs';
import { changed, isWorking, navigate, state } from '../core/state';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { projectIcon } from '../ui/project-icon';
import { repoLabel } from '../core/repo-label';
import { archivedChatsLink } from './chat-list';
import { chatRow, sectionHeading } from './nav';
import { Rows } from '../ui/kept-row';
import { activity } from '../ui/activity';

/** Folded repositories, remembered on this device. */
const foldedPref = json<string[]>('cortex.codeFolded', () => []);
/** Repositories whose archived tasks are shown, until the app restarts. */
const showingArchived = new Set<string>();

function toggleFolded(repoId: string) {
  const folded = new Set(foldedPref.get());
  if (!folded.delete(repoId)) folded.add(repoId);
  foldedPref.set([...folded]);
  changed();
}

function taskRow(task: CodeTask, confidential: boolean): Parameters<Rows['append']> {
  const first = taskConversation(task, activityOf(task, state.taskStatus));
  const others = task.conversations.filter((id) => id !== first);
  const title = confidential ? 'A confidential chat' : task.title;
  const open = state.view.kind === 'chat' && task.conversations.includes(state.view.id);
  const running = task.conversations.some(isWorking);
  const row = h(
    'div',
    {
      class: `conv-link nested code-task-row${open ? ' active' : ''}`,
      'data-row': task.id,
      title: confidential ? title : `${title}\n${task.branch}`,
      onclick: () => first && navigate({ kind: 'chat', id: first }),
    },
    h('span', { class: `conv-title${confidential ? ' app-text' : ' no-translate'}`, dir: 'auto', title }, title),
    // The badge already says "Working" with its pulse; a chat of the task running before the
    // status catches up shows the pulse on its own.
    running && state.taskStatus.get(task.id)?.kind !== 'running' ? activity('task') : null,
    taskBadge(task)
  );
  // The task's other chats (another agent, a chat started in its worktree) sit under it.
  const extra = others.map((id) => {
    const c = state.conversations.find((s) => s.id === id);
    return c && !c.archived ? chatRow(c, { nested: true, title: c.confidential ? 'A confidential chat' : c.title }) : null;
  });
  return [row, ...extra.filter((e) => e !== null)];
}

function repoGroup(group: RepoGroup, folded: boolean, confidential: ReadonlySet<string>): Parameters<Rows['append']> {
  const { repo, active, archived } = group;
  const label = repoLabel(repo, state.projects, state.repos);
  const count = active.length;
  const boardOpen = state.view.kind === 'board' && state.view.repoId === repo.id;
  const fold = h(
    'button',
    {
      class: `conv-link code-repo-row${boardOpen ? ' active' : ''}`,
      'aria-expanded': folded ? 'false' : 'true',
      title: repo.path,
      on: { click: () => toggleFolded(repo.id) },
    },
    projectIcon(label.icon, 15),
    h('span', { class: 'conv-title no-translate', dir: 'auto' }, label.name),
    h('span', { class: 'code-repo-count app-text', title: activeTasksTitle(count) }, String(count))
  );
  // Beside the header, not in it: a button cannot hold another, and the header's text is the user's.
  const board = h(
    'button',
    { class: `icon-btn tiny code-repo-board${boardOpen ? ' active' : ''}`, title: 'Task board', 'aria-label': 'Task board', 'aria-current': boardOpen ? 'page' : undefined, on: { click: () => navigate({ kind: 'board', repoId: repo.id }) } },
    icon('columns', 14)
  );
  const head = h('div', { class: 'code-repo-line', 'data-row': repo.id }, fold, board);
  if (folded) return [head];
  const out: Parameters<Rows['append']> = [head];
  for (const task of active) out.push(...taskRow(task, confidential.has(task.id)));
  if (!active.length) out.push(h('p', { class: 'sidebar-empty nested' }, 'No active tasks.'));
  if (archived.length) {
    const showing = showingArchived.has(repo.id);
    out.push(
      h(
        'button',
        {
          class: 'nav-link sub code-archived-row',
          'data-row': ['archived', repo.id].join(),
          'aria-expanded': showing ? 'true' : 'false',
          on: {
            click: () => {
              if (!showingArchived.delete(repo.id)) showingArchived.add(repo.id);
              changed();
            },
          },
        },
        icon('archive', 14),
        h('span', { class: 'nav-label' }, plural(archived.length, { one: 'One archived task', other: '{0} archived tasks' }))
      )
    );
    if (showing) for (const task of archived) out.push(...taskRow(task, confidential.has(task.id)));
  }
  return out;
}

/** The Code pillar's list under the navigation. */
export function renderCodeList(): Rows {
  const newSession = h('button', { class: 'icon-btn tiny', title: 'New Code chat', on: { click: () => navigate({ kind: 'home', code: true }) } }, icon('plus', 15));
  const section = new Rows();
  section.append(sectionHeading('Tasks', newSession));
  const packages = state.view.kind === 'page' && state.view.page === 'packages';
  // Only once there is a repository: without one the page has nothing to say.
  if (state.repos.length)
    section.append(
      h(
        'button',
        { class: `nav-link${packages ? ' active' : ''}`, 'aria-current': packages ? 'page' : undefined, on: { click: () => navigate({ kind: 'page', page: 'packages' }) } },
        icon('outputs', 18),
        h('span', { class: 'nav-label' }, 'Code packages')
      )
    );
  const { groups, loose } = groupCodeList(state.repos, state.codeTasks, state.conversations);
  const confidential = confidentialTasks(state.codeTasks, state.conversations);
  const folded = new Set(foldedPref.get());
  if (!groups.length && !loose.length) section.append(h('p', { class: 'sidebar-empty' }, 'No Code chats yet'));
  for (const [owner, repos] of grouped(
    groups.map((g) => g.repo),
    'repoIds',
    listScope()
  )) {
    section.append(h('div', { class: 'sidebar-date' }, projectLabel(owner)));
    for (const repo of repos) section.append(...repoGroup(groups.find((g) => g.repo.id === repo.id)!, folded.has(repo.id), confidential));
  }
  if (loose.length && matchesScope(null, listScope())) {
    section.append(h('div', { class: 'sidebar-date' }, 'No repository'));
    for (const c of loose) section.append(chatRow(c));
  }
  const archivedChats = archivedChatsLink();
  if (archivedChats) section.append(archivedChats);
  return section;
}
