/**
 * Library's tabs: the former "Context" items (knowledge, skills, libraries, workflows, resources,
 * apps and the instructions dialog), drawn above each of their pages so one is never more than a
 * click from another. Interim: R2.10 makes them one Library page and this row goes.
 */
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { openInstructions } from '../pages/instructions';
import { LIBRARY_PAGES } from '../core/pillars';
import { navigate, type Page, type View } from '../core/state';

const LABELS: Partial<Record<Page, string>> = {
  knowledge: 'Knowledge',
  skills: 'Skills',
  libraries: 'Libraries',
  workflows: 'Workflows',
  resources: 'Resources',
  apps: 'Apps',
};

export function libraryTabs(view: View): HTMLElement {
  const current = view.kind === 'page' ? view.page : null;
  const tab = (page: Page) =>
    h(
      'button',
      {
        class: `tab${current === page ? ' active' : ''}`,
        role: 'tab',
        'aria-selected': String(current === page),
        on: { click: () => navigate({ kind: 'page', page }) },
      },
      LABELS[page] ?? page
    );
  return h(
    'div',
    { class: 'library-tabs' },
    h('span', { class: 'library-tabs-title' }, icon('library', 16), 'Library'),
    h('div', { class: 'tabs', role: 'tablist', 'aria-label': 'Library' }, LIBRARY_PAGES.map(tab), h('button', { class: 'tab', on: { click: () => void openInstructions() } }, 'Instructions'))
  );
}
