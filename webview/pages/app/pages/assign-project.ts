/** All project moves go through the checked ownership command. */
import type { Project } from '../core/api';
import { call } from '../core/call';
import { ownerOf, projectLabel, type Resource } from '../core/project-owners';
import { changed, state } from '../core/state';
import { confirmDialog } from '../ui/overlay';

export async function assign(key: Resource, id: string, to: string | null) {
  const from = ownerOf(key, id);
  if ((from?.id ?? null) === to) return;
  if (from && to && !(await confirmDialog('Move to another project?', [projectLabel(from), projectLabel(state.projects.find((p) => p.id === to))].join(' → '), 'Move', false))) return;
  const resource = key === 'repoIds' ? { repository: id } : { agent: id };
  state.projects = await call<Project[]>('chat_project_assign', { resource, from: from?.id ?? null, to });
  changed();
}
