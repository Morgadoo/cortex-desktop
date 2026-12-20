/** Resolve a configured native model before an explicit project submission. */
import type { ProfilesView, ModelView } from '../core/generated/ipc';
import { runsHere } from './composer/private-answer';
import { textPref } from '../core/prefs';

/** A device preference for this exact link. Moving a repository cannot change another project's provider. */
export const repositoryModel = (project: string, repo: string) => textPref(`cortex.repositoryModel.${JSON.stringify([project, repo])}`);

export function resolveExecution(override: string, role: string | null, repoDefault: string | null, view: ProfilesView, models: ModelView[], runner: string) {
  const ref = override || role || repoDefault;
  const profile = (view.settings.private ? view.local : view.cloud).find((c) => `profile/${c.profile}` === ref);
  const model = profile ? profile.reference : ref;
  if (runner || !model || !models.some((m) => m.reference === model && m.tools && !['profile', 'auto', 'acp', 'agentcli'].includes(m.vendor)) || (view.settings.private && !runsHere(view, model))) return null;
  return model;
}
