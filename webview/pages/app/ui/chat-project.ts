/** The same project names and scope choices in both Chat lists. */
import { state } from '../core/state';
import { openProject } from '../core/project-page';
import type { Scope } from '../core/chat-organisation';
import { h, clear } from './h';
import { modal } from './overlay';
import { projectIcon } from './project-icon';

export function projectName(id: Scope) {
  if (id === undefined) return 'All projects';
  if (id === null) return 'No project';
  const p = state.projects.find((p) => p.id === id);
  if (!p) return 'Project unavailable';
  return state.projects.some((other) => other.name === p.name && other.id !== id) ? `${p.name} · ${id.slice(-6)}` : p.name;
}
export function projectBadge(id: Scope) {
  if (!id) return null;
  return h(
    'button',
    {
      class: 'tag chat-project conv-title',
      title: projectName(id),
      on: {
        click: (e) => {
          e.stopPropagation();
          openProject(id);
        },
      },
    },
    projectName(id)
  );
}
export function chooseProject(title: string, pick: (value: Scope) => void, filtering: boolean, current: Scope, policy?: (mode: string) => string) {
  void modal((close) => {
    const search = h('input', { class: 'input', placeholder: 'Search projects' });
    const list = h('div', { class: 'menu' });
    const recent = new Map([...state.conversations].reverse().map((c) => [c.projectId, c.updatedAt] as const));
    const projects = [...state.projects].sort((a, b) => (recent.get(b.id) ?? '').localeCompare(recent.get(a.id) ?? '') || a.name.localeCompare(b.name));
    const option = (id: Scope, icon?: SVGElement | HTMLElement, note?: string) =>
      h(
        'button',
        {
          class: `menu-item${current === id ? ' selected' : ''}`,
          on: {
            click: () => {
              close();
              pick(id);
            },
          },
        },
        icon,
        h('span', {}, h('span', { class: id ? 'conv-title' : '' }, projectName(id)), note ? h('div', { class: 'muted small' }, note) : null)
      );
    function draw() {
      clear(
        list,
        filtering ? option(undefined) : null,
        projects.filter((p) => projectName(p.id).toLowerCase().includes(search.value.trim().toLowerCase())).map((p) => option(p.id, projectIcon(p.icon, 16), policy?.(p.shareMode))),
        filtering ? option(null) : null
      );
    }
    search.oninput = draw;
    const box = h('div', { class: 'dialog-small' }, h('h2', {}, title), search, list);
    box.onkeydown = (e) => {
      const rows = Array.from(list.querySelectorAll('button'));
      if (e.key === 'Enter' && e.target === search) {
        if (search.value.trim() && filtering) {
          // All projects and No project bookend the actual search results.
          if (rows.length > 2) rows[1]?.click();
        } else rows[0]?.click();
        return;
      }
      if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
      e.preventDefault();
      const i = rows.indexOf(document.activeElement as HTMLButtonElement);
      (rows[i + (e.key === 'ArrowDown' ? 1 : -1)] ?? search).focus();
    };
    draw();
    return box;
  });
}
export function projectPicker(scope: Scope, pick: (value: Scope) => void) {
  return h(
    'div',
    { class: 'chat-scope' },
    h('button', { class: 'btn btn-secondary', on: { click: () => chooseProject('Projects', pick, true, scope) } }, h('span', { class: scope ? 'conv-title' : '' }, projectName(scope))),
    scope !== undefined ? h('button', { class: 'link-btn', on: { click: () => pick(undefined) } }, 'Clear') : null
  );
}
