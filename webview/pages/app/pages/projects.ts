/**
 * The Projects pillar's page: the person's own tasks, which belong to no project (R4.9); the
 * projects, each with its next step and its state, active ones first, each opening its own page
 * (`pages/project-home.ts`); and "New project", which opens the new project's page at once
 * (report 03 §5 n.º 29).
 */
import { api, type TasksOverview } from '../core/api';
import { byState, OWN_LIST, summaryOf } from '../core/tasks';
import { plural } from '../core/plural';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { projectIcon } from '../ui/project-icon';
import { promptText } from '../ui/overlay';
import { changed, state } from '../core/state';
import { openProject } from '../core/project-page';
import { badge, button, emptyState, pageHeader } from '../ui/ui';
import { PROJECT_STATES } from './project-settings';
import { taskList } from './project-tasks';

/** Asks for a name, creates a project and opens its page (the sidebar's `+` and this page's button). */
export async function newProject() {
  const name = await promptText('New project', '', 'Project name');
  if (!name) return;
  const project = { id: crypto.randomUUID(), name, instructions: '', tone: '', icon: '', libraryId: null, repoIds: [], agentIds: [], shareMode: 'cards' as const, sources: [] };
  state.projects = await api.saveProject(project);
  changed();
  openProject(project.id);
}

const addButton = () => button({ variant: 'primary', icon: 'plus', label: 'New project', onClick: () => void newProject() });

export class ProjectsPage {
  readonly el = h('div', { class: 'page projects-page' });
  readonly key = 'page:projects';
  private list = h('div', { class: 'project-rows' });
  /** What the list was drawn from, so a redraw for something else leaves it alone. */
  private drawn = '';
  /** The person's own list: what belongs to no project, reminders included. */
  private own = taskList({ projectId: OWN_LIST, empty: 'What belongs to no project goes here. You can also ask in a chat: “remind me tomorrow at 9 to call Ana”.' });
  /** Each project's state and next step, read again when a list changes. */
  private overview: TasksOverview | null = null;
  private overviewFor: string | null = null;

  constructor() {
    this.el.append(
      pageHeader('Projects', 'Chats that share instructions, files and tasks. A new chat in a project starts with them.', addButton()),
      h('section', { class: 'own-tasks', 'aria-labelledby': 'own-tasks-heading' }, h('h2', { id: 'own-tasks-heading' }, 'Your tasks'), this.own.el),
      this.list
    );
    this.update();
  }

  private readOverview() {
    const key = [...state.tasks].join();
    if (key === this.overviewFor) return;
    this.overviewFor = key;
    void api.tasksOverview().then(
      (overview) => {
        this.overview = overview;
        this.update();
      },
      () => undefined // The rows still show, without next steps.
    );
  }

  update() {
    this.own.update?.();
    this.readOverview();
    const chats = (id: string) => state.conversations.filter((c) => !c.archived && c.projectId === id).length;
    const projects = byState(state.projects, this.overview);
    const key = JSON.stringify([projects.map((p) => [p.id, p.name, p.icon, chats(p.id)]), this.overview?.lists.map((l) => [l.projectId, l.state, l.open, l.next?.title])]);
    if (key === this.drawn) return;
    this.drawn = key;
    if (!state.projects.length) {
      clear(this.list, emptyState('folder', 'No projects yet', 'A project keeps the chats of one piece of work together, with the instructions and files they share.', addButton()));
      return;
    }
    clear(
      this.list,
      projects.map((p) => {
        const n = chats(p.id);
        const tasks = summaryOf(this.overview, p.id);
        const resting = tasks && tasks.state !== 'active' ? PROJECT_STATES.find((s) => s.id === tasks.state) : undefined;
        return h(
          'button',
          { class: `project-row${resting ? ' resting' : ''}`, on: { click: () => openProject(p.id) } },
          projectIcon(p.icon, 18),
          h(
            'span',
            { class: 'project-row-main' },
            h('span', { class: 'project-row-name' }, p.name),
            // What comes next, in the person's words: the reason to open the project.
            tasks?.next && !resting ? h('span', { class: 'project-row-next' }, icon('star', 12), h('span', { class: 'no-translate' }, tasks.next.title)) : null
          ),
          resting ? badge(resting.label) : null,
          tasks?.open ? h('small', { class: 'muted' }, plural(tasks.open, { one: '{0} task to do', other: '{0} tasks to do' })) : null,
          h('small', { class: 'muted' }, plural(n, { one: '{0} chat', other: '{0} chats' }))
        );
      })
    );
  }
}
