/** Project changes always require an explicit choice after seeing the sharing policy. */
import { api } from '../core/api';
import { changed, navigate, state } from '../core/state';
import { UNDO_MS } from '../core/undo';
import { chooseProject, projectName } from '../ui/chat-project';
import { confirmDialog, toast, actionToast } from '../ui/overlay';
import { translate } from '../core/i18n';
import type { ChatAssignment } from '../core/generated/ipc';

export function assignmentLabel(current: string | null) {
  return current ? 'Change project…' : 'Add to project…';
}
export function moveToProject(id: string) {
  const row = state.conversations.find((c) => c.id === id);
  if (!row) return;
  if (!state.projects.length) return toast('No projects yet.');
  chooseProject(
    assignmentLabel(row.projectId),
    (to) => {
      if (to) void assignProject(id, to);
    },
    false,
    row.projectId
  );
}

export async function assignProject(id: string, to: string | null) {
  const row = state.conversations.find((c) => c.id === id);
  if (!row || row.projectId === to) return;
  const from = row.projectId;
  const mode = state.projects.find((p) => p.id === to)?.shareMode ?? null;
  const previous = state.projects.find((p) => p.id === from)?.shareMode ?? null;
  if (to && !mode) return toast('Project unavailable', 'error');
  const policy = !to
    ? 'The chat stays in Chats.'
    : mode === 'off'
      ? 'This project does not share its chats with each other.'
      : !row.shareWithProject || row.confidential
        ? 'Project chats share summaries. This chat will not contribute a summary.'
        : 'Other chats in this project can use a summary of this chat.';
  const name = (key: string | null) => (key ? projectName(key) : (translate('No project') ?? 'No project'));
  const change = { id, from, to, mode, sharing: row.shareWithProject, confidential: row.confidential };
  if (!(await confirmDialog(to ? assignmentLabel(from) : 'Remove from project', [`${name(from)} → ${name(to)}`, policy, 'Undo cannot retract knowledge already used.'], 'Confirm', false))) return;
  if (!(await save(change))) return;
  actionToast(
    to ? `Added to ${projectName(to)}` : 'Removed from project',
    'Undo',
    async () => {
      if (from && !state.projects.some((p) => p.id === from)) return toast('The previous project no longer exists.', 'error');
      if (await save({ ...change, from: to, to: from, mode: previous })) toast('Undone.');
    },
    UNDO_MS,
    { label: 'Show chat', act: () => navigate({ kind: 'chat', id }) }
  );
}
async function save(change: ChatAssignment) {
  try {
    await api.assignProject(change);
  } catch (error) {
    toast(
      String(error) === 'missing-project'
        ? 'Project unavailable'
        : String(error) === 'running'
          ? 'Wait for the reply to finish.'
          : String(error) === 'stale'
            ? 'The chat or sharing settings changed. Try again.'
            : 'Could not save the project change.',
      'error'
    );
    return false;
  }
  const row = state.conversations.find((c) => c.id === change.id);
  if (row) row.projectId = change.to;
  changed();
  return true;
}
