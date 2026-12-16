/**
 * The Projects pillar's page: the projects, each opening its own page (`pages/project-home.ts`),
 * and "New project", which opens the new project's page at once (report 03 §5 n.º 29).
 */
import { api } from '../core/api';
import { plural } from '../core/plural';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { promptText } from '../ui/overlay';
import { changed, state } from '../core/state';
import { openProject } from '../core/project-page';
import { button, emptyState, pageHeader } from '../ui/ui';

/** Asks for a name, creates a project and opens its page (the sidebar's `+` and this page's button). */
export async function newProject() {
  const name = await promptText('New project', '', 'Project name');
  if (!name) return;
  const project = { id: crypto.randomUUID(), name, instructions: '', tone: '', icon: '', libraryId: null, shareMode: 'cards' as const, sources: [] };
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

  constructor() {
    this.el.append(pageHeader('Projects', 'Chats that share instructions and files. A new chat in a project starts with them.', addButton()), this.list);
    this.update();
  }

  update() {
    const chats = (id: string) => state.conversations.filter((c) => !c.archived && c.projectId === id).length;
    const key = JSON.stringify(state.projects.map((p) => [p.id, p.name, p.icon, chats(p.id)]));
    if (key === this.drawn) return;
    this.drawn = key;
    if (!state.projects.length) {
      clear(this.list, emptyState('folder', 'No projects yet', 'A project keeps the chats of one piece of work together, with the instructions and files they share.', addButton()));
      return;
    }
    clear(
      this.list,
      state.projects.map((p) => {
        const n = chats(p.id);
        return h(
          'button',
          { class: 'project-row', on: { click: () => openProject(p.id) } },
          p.icon ? h('span', { class: 'project-icon' }, p.icon) : icon('folder', 18),
          h('span', { class: 'project-row-name' }, p.name),
          h('small', { class: 'muted' }, plural(n, { one: '{0} chat', other: '{0} chats' }))
        );
      })
    );
  }
}
