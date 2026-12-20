/** Search projects by name or ID; popover handles Escape, arrow keys and focus return. */
import { listScope, noProject, projectLabel, recentProjects } from '../core/project-owners';
import { navigate, state } from '../core/state';
import { clear, h } from './h';
import { popover } from './overlay';
import { button } from './ui';

export function switcher(label: string, choose: (id?: string) => void, create?: () => void) {
  const trigger = button({
    variant: 'secondary',
    label,
    onClick: () => {
      const search = h('input', { class: 'input', type: 'search', placeholder: 'Search projects', 'aria-label': 'Search projects' });
      const rows = h('div', { class: 'project-options' });
      const item = (text: string, go: () => void) =>
        h(
          'button',
          {
            class: 'menu-item',
            on: {
              click: () => {
                close();
                go();
              },
            },
          },
          text
        );
      const render = () => {
        const q = search.value.toLocaleLowerCase().trim();
        clear(
          rows,
          recentProjects(state.projects)
            .filter((p) => [p.name, p.id].join(' ').toLocaleLowerCase().includes(q))
            .map((p) => item(projectLabel(p), () => choose(p.id))),
          item('All projects', () => choose()),
          create ? item('New project', create) : item('No project', () => choose(noProject))
        );
      };
      render();
      const close = popover(trigger, h('div', { class: 'menu' }, search, rows));
      search.addEventListener('input', render);
      search.addEventListener('keydown', (e) => {
        const first = rows.querySelector('button');
        if (e.key === 'Enter') {
          e.preventDefault();
          first?.click();
        }
        if (e.key === 'ArrowDown') {
          e.preventDefault();
          e.stopPropagation();
          first?.focus();
        }
      });
      search.focus();
    },
  });
  trigger.classList.add('project-switcher');
  return trigger;
}

export function projectFilter() {
  const scope = listScope();
  const v = state.view;
  const choose = (id?: string) => {
    if (v.kind === 'home' || v.kind === 'page') navigate({ ...v, scope: id });
  };
  return h('div', { class: 'project-repository' }, switcher(scope ? projectLabel(state.projects.find((p) => p.id === scope)) : 'All projects', choose), scope ? button({ label: 'Clear filter', onClick: () => choose() }) : null);
}
