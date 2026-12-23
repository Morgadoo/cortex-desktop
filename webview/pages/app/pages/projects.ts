/** Projects and personal tasks, with local search and layout choices. */
import { statusChip } from '../ui/status';
import { api, type TasksOverview } from '../core/api';
import { OWN_LIST } from '../core/tasks';
import { viewSwitch } from '../ui/view-switch';
import { translate } from '../core/i18n';
import { age, projectRows } from './project-browser';
import { clear, h } from '../ui/h';
import { KeyedRows } from '../ui/keyed-rows';
import { icon } from '../ui/icons';
import { projectIcon } from '../ui/project-icon';
import { promptText } from '../ui/overlay';
import { state } from '../core/state';
import { createProject } from '../ui/chat-project';
import { openProject } from '../core/project-page';
import { badge, button, emptyState, pageHeader } from '../ui/ui';
import { PROJECT_STATES } from './project-settings';
import { taskList } from './project-tasks';
import { localeOf } from '../core/locale';

/** Asks for a name, creates a project and opens its page (the sidebar's `+` and this page's button). */
export async function newProject() {
  const name = await promptText('New project', '', 'Project name', 'Create');
  if (!name) return;
  const project = await createProject(name);
  openProject(project.id);
}

const addButton = () => button({ variant: 'primary', icon: 'plus', label: 'New project', onClick: () => void newProject() });

export class ProjectsPage {
  readonly el = h('div', { class: 'page projects-page' });
  readonly key = 'page:projects';
  private list = h('div', { class: 'project-rows' });
  private rows = new KeyedRows();
  private empty: 'none' | 'filtered' | null = null;
  /** The person's own list: what belongs to no project, reminders included. */
  private own = taskList({ projectId: OWN_LIST, empty: 'What belongs to no project goes here. You can also ask in a chat: “remind me tomorrow at 9 to call Ana”.' });
  /** Each project's state and next step, read again when a list changes. */
  private overview: TasksOverview | null = null;
  private overviewFor: string | null = null;

  private search = h('input', { class: 'input', type: 'search', placeholder: 'Search projects', 'aria-label': 'Search projects' });
  private sort = h('select', { class: 'input', 'aria-label': 'Sort' }, h('option', { value: 'recent' }, 'Recent activity'), h('option', { value: 'name' }, 'Name'));
  private controls = h(
    'div',
    { class: 'project-controls' },
    this.search,
    this.sort,
    viewSwitch('cortex.projects.view', ['list', 'cards'], this.list, () => this.update())
  );
  constructor() {
    this.search.addEventListener('input', () => this.update());
    this.sort.addEventListener('change', () => this.update());
    this.el.append(
      pageHeader('Projects', 'Chats that share instructions, files and tasks. A new chat in a project starts with them.', addButton()),
      h('section', { class: 'own-tasks', 'aria-labelledby': 'own-tasks-heading' }, h('h2', { id: 'own-tasks-heading' }, 'Your tasks'), this.own.el),
      this.controls,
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
    this.controls.hidden = !state.projects.length;
    this.search.hidden = state.projects.length <= 6;
    if (this.search.hidden) this.search.value = '';
    const locale = localeOf();
    const projects = projectRows(state.projects, state.conversations, state.codeTasks, this.overview, this.search.value, this.sort.value === 'name', locale);
    if (!projects.length) {
      const empty = state.projects.length ? 'filtered' : 'none';
      if (empty === this.empty) return;
      this.empty = empty;
      this.rows = new KeyedRows();
      clear(this.list, empty === 'filtered' ? h('p', { class: 'muted' }, 'No matching projects') : emptyState('folder', 'No projects yet', 'Group related chats in a project to share files and instructions.', addButton()));
      return;
    }
    if (this.empty) clear(this.list);
    this.empty = null;
    const now = Date.now();
    const formatter = new Intl.RelativeTimeFormat(locale, { style: 'short' });
    const count = (symbol: string, title: string, n: number) => h('span', { title, 'aria-label': `${translate(title) ?? title}: ${n}` }, icon(symbol, 14), String(n));
    this.rows.update(this.list, projects, ({ project: p, description, at, chats, tasks, agents }) => {
      const label = age(at, locale, now, formatter);
      const resting = tasks && tasks.state !== 'active' ? PROJECT_STATES.find((s) => s.id === tasks.state) : undefined;
      const next = resting ? undefined : tasks?.next?.title;
      return {
        key: p.id,
        fields: [locale, p.name, p.icon, description, chats, agents, resting?.id, tasks?.open ?? 0, next, label],
        render: () => {
          return h(
            'button',
            { class: `project-row${resting ? ' resting' : ''}`, on: { click: () => openProject(p.id) } },
            h('span', { class: 'project-tile' }, projectIcon(p.icon, 20)),
            h(
              'span',
              { class: 'project-row-main' },
              h('span', { class: 'project-row-name no-translate' }, p.name),
              description ? h('small', { class: 'muted no-translate', title: description }, description) : null,
              // What comes next, in the person's words: the reason to open the project.
              next !== undefined ? h('span', { class: 'project-row-next' }, icon('star', 12), h('span', { class: 'no-translate' }, next)) : null
            ),
            resting?.id === 'done' ? statusChip('done', resting.label) : resting ? badge(resting.label) : null,
            h('small', { class: 'project-counts muted' }, count('chat', 'Chats', chats), count('checklist', 'Tasks', tasks?.open ?? 0), count('sparkle', 'Agents', agents)),
            h('small', { class: 'project-age muted' }, label)
          );
        },
      };
    });
  }
}
