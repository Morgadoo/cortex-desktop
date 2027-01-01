/** Projects in the sidebar: the list, each opening its page, and a project's menu. */
import { api } from '../core/api';
import { assignProject } from '../chat/assignment';
import { refreshConversations } from '../chat/send';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { projectIcon } from '../ui/project-icon';
import { popover, promptText, confirmDialog, undoToast } from '../ui/overlay';
import { reported, shown as alreadyShown } from '../core/call';
import { afterUndoWindow, UNDO_MS } from '../core/undo';
import { changed, navigate, state } from '../core/state';
import { isProjectShown, openProject } from '../core/project-page';
import { chatRow, sectionHeading } from './nav';
import { pressed, Rows } from '../ui/kept-row';
import { newProject } from '../pages/projects';
import { projectSettings } from '../pages/project-settings';
import { draggable, projectsOrder, projectTarget, sidebarOrder } from './sidebar-drag';

function moveChat(id: string, projectId: string) {
  void assignProject(id, projectId);
}

/** Chat and Projects normally occupy the same space. Reveal targets during a chat drag. */
export function projectTargets() {
  const projects = projectsOrder.sort(state.projects);
  const targets = h('div', { class: 'project-targets', 'data-row': projects.map((p) => p.id).join() });
  for (const p of projects) {
    const row = h('div', { class: 'conv-link project' }, projectIcon(p.icon, 16), h('span', { class: 'conv-title', dir: 'auto' }, p.name));
    projectTarget(row, p.id, moveChat);
    targets.append(row);
  }
  return targets;
}

/** The order of each project's chats, one for all drawings, as the rows stay. */
const orders = new Map<string, ReturnType<typeof sidebarOrder>>();

export function renderProjects(): Rows {
  const add = h('button', { class: 'icon-btn tiny', title: 'New project', on: { click: () => void newProject() } }, icon('plus', 15));
  const section = new Rows();
  section.append(sectionHeading('Projects', add));
  const projects = projectsOrder.sort(state.projects);
  for (const project of projects) {
    const active = isProjectShown(state.view, project.id);
    const more = h('button', { class: 'icon-btn tiny row-more', title: 'More' }, icon('more', 16));
    more.onclick = (e) => {
      e.stopPropagation();
      projectMenu(pressed(e), project.id);
    };
    const row = h(
      'div',
      { class: `conv-link project${active ? ' active' : ''}`, 'data-row': project.id, 'aria-current': active ? 'page' : undefined, on: { click: () => openProject(project.id) } },
      projectIcon(project.icon, 16),
      h('span', { class: 'conv-title', dir: 'auto' }, project.name),
      more
    );
    projectTarget(row, project.id, moveChat);
    section.append(draggable(row, { id: project.id, order: projectsOrder }, changed));
    const order = orders.get(project.id) ?? sidebarOrder(['project', project.id].join('.'));
    orders.set(project.id, order);
    const chats = order.sort(state.conversations.filter((c) => !c.archived && c.projectId === project.id));
    section.append(...chats.map((c) => chatRow(c, { nested: true, order })));
  }
  return section;
}

function projectMenu(anchor: HTMLElement, id: string) {
  const project = state.projects.find((p) => p.id === id);
  if (!project) return;
  const close = popover(
    anchor,
    h(
      'div',
      { class: 'menu' },
      h(
        'button',
        {
          class: 'menu-item',
          on: {
            click: async () => {
              close();
              const name = await promptText('Rename project', project.name, '', 'Rename');
              if (name) {
                state.projects = await api.saveProject({ ...project, name });
                changed();
              }
            },
          },
        },
        icon('edit', 16),
        'Rename'
      ),
      h(
        'button',
        {
          class: 'menu-item',
          on: {
            click: () => {
              close();
              void projectSettings(id);
            },
          },
        },
        icon('settings', 16),
        'Project settings'
      ),
      h('div', { class: 'menu-sep' }),
      h(
        'button',
        {
          class: 'menu-item danger',
          on: {
            click: async () => {
              close();
              if (
                await confirmDialog('Delete project?', [
                  'Its chats stay, outside any project.',
                  ...(project.repoIds.length || project.agentIds.length
                    ? [
                        'Repositories and agents will be detached. Their files and history stay.',
                        ...state.repos.filter((r) => project.repoIds.includes(r.id)).map((r) => r.name),
                        ...state.agents.filter((a) => project.agentIds.includes(a.id)).map((a) => a.name),
                      ]
                    : []),
                ])
              ) {
                const shown = isProjectShown(state.view, id);
                // A project has no bin: it leaves the list now and is deleted once the Undo toast
                // is over (UX audit U1-05), so Undo has nothing to put back.
                state.projects = state.projects.filter((p) => p.id !== id);
                changed();
                // Its page (or a new chat in it) has nothing left to show: back to the list.
                if (shown) navigate({ kind: 'page', page: 'projects' });
                const pending = afterUndoWindow(async () => {
                  state.projects = await reported(api.deleteProject(id)).catch(() => api.projects().catch(() => state.projects));
                  await refreshConversations();
                  changed();
                });
                undoToast(
                  'Project deleted.',
                  () => {
                    if (!pending.undo()) return;
                    void reported(api.projects()).then((all) => {
                      state.projects = all;
                      changed();
                    }, alreadyShown);
                  },
                  UNDO_MS
                );
              }
            },
          },
        },
        icon('trash', 16),
        'Delete'
      )
    )
  );
}
