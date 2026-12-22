/** All project moves go through the checked ownership command. */
import type { Project } from '../core/api';
import { call } from '../core/call';
import { ownerOf, projectLabel, type Resource } from '../core/project-owners';
import { changed, state } from '../core/state';
import { h } from '../ui/h';
import { confirmDialog } from '../ui/overlay';

export async function assign(key: Resource, id: string, to: string | null) {
  const from = ownerOf(key, id);
  if ((from?.id ?? null) === to) return;
  if (from && to && !(await confirmDialog('Move to another project?', [projectLabel(from), projectLabel(state.projects.find((p) => p.id === to))].join(' → '), 'Move', false))) return;
  const resource = key === 'repoIds' ? { repository: id } : { agent: id };
  state.projects = await call<Project[]>('chat_project_assign', { resource, from: from?.id ?? null, to });
  changed();
}

/** A picker of the project that owns an item, with "No project" first. */
export function projectSelect(owner: string | undefined): HTMLSelectElement {
  return h(
    'select',
    { class: 'input' },
    h('option', { value: '' }, 'No project'),
    state.projects.map((p) => h('option', { value: p.id, selected: p.id === owner }, projectLabel(p)))
  );
}
