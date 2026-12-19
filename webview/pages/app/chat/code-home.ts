/**
 * The Código pillar's home (report 04 L4): a space of its own, not a chat greeting. The title and
 * what the space is for, its three actions (add a repository, new task, import sessions), the
 * repositories with their tasks (`code-tasks.ts`), a quick session in a folder (the message box
 * the caller passes), and the external agents (ACP) that used to sit in Settings.
 */
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { projectIcon } from '../ui/project-icon';
import { repoLabel } from '../core/repo-label';
import { button } from '../ui/ui';
import { popover } from '../ui/overlay';
import { state } from '../core/state';
import type { Repo } from '../core/generated/ipc';
import { acpCard } from '../settings/models';
import { importCodingSessions } from '../settings/profile';
import { codeTasks, newTask, pickRepository } from './code-tasks';

/** The home's content; `quick` is the folder sentence, the message box and the worktree switch. */
export function codeHome(quick: HTMLElement[]): HTMLElement {
  const actions = h('div', { class: 'code-home-actions' });
  const list = codeTasks(() => drawActions());
  // New task: straight to its title with one repository, a menu of them with several.
  const startTask = (anchor: HTMLElement) => {
    const repos = state.repos;
    if (repos.length === 1) return void newTask(repos[0]!, list.refresh);
    const choose = (repo: Repo) => {
      close();
      void newTask(repo, list.refresh);
    };
    const close = popover(
      anchor,
      h(
        'div',
        { class: 'menu' },
        h('div', { class: 'menu-heading' }, 'Which repository?'),
        repos.map((repo) => {
          const label = repoLabel(repo, state.projects);
          return h('button', { class: 'menu-item', title: repo.path, on: { click: () => choose(repo) } }, projectIcon(label.icon, 15), h('span', { class: 'no-translate' }, label.name));
        })
      ),
      'below',
      { focus: true }
    );
  };
  const drawActions = () => {
    const none = state.repos.length === 0;
    const task = button({ variant: 'primary', icon: 'plus', label: 'New task', title: none ? 'Add a repository first' : 'A task works on a branch of its own, in its own folder', onClick: () => startTask(task) });
    task.disabled = none;
    clear(
      actions,
      button({ variant: 'secondary', icon: 'folder', label: 'Add a repository', onClick: () => void pickRepository(list.refresh) }),
      task,
      button({ variant: 'secondary', icon: 'download', label: 'Import sessions', title: 'Claude Code and Codex sessions on this computer become Code chats', onClick: () => importCodingSessions() })
    );
  };
  drawActions();
  const agents = h('section', { class: 'code-home-agents', id: 'code-external-agents' }, h('h2', { class: 'code-tasks-title' }, 'External agents'));
  void acpCard().then((card) => agents.append(card));
  return h(
    'div',
    { class: 'code-home-inner' },
    h('div', { class: 'code-home-head' }, h('h1', { class: 'code-home-title' }, icon('code', 26), 'Code'), h('p', { class: 'muted' }, 'Repositories, tasks that each work on a branch of their own, and the agents that help.'), actions),
    list.el,
    h('section', { class: 'code-home-quick' }, h('h2', { class: 'code-tasks-title' }, 'Chat in a folder'), quick),
    agents
  );
}
