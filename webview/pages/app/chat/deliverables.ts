/**
 * A code task's deliverables (R3.11, report 09 §10): the artifacts made in its chats, listed from
 * the Changes panel, and "Copy to repository", which writes one into the task's worktree at a
 * path the person confirms. The backend refuses paths outside the worktree, links and `.git`;
 * this module asks for the path, asks before replacing a file and says why a copy was refused.
 */
import { invoke, reportError } from '../core/call';
import type { CopyOutcome, GalleryItem, Refusal } from '../core/generated/ipc';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { confirmDialog, modal, popover, toast } from '../ui/overlay';
import { kindDef } from '../canvas/gallery-model';
import { plural } from '../core/plural';

/** Why a copy was refused, as a whole sentence. */
const REFUSED: Record<Refusal, string> = {
  invalid: 'That path is not a valid file name on every system. Use letters, digits, - and _ between the slashes.',
  outside: 'The file must go inside the task’s folder: no absolute path and no “..”.',
  link: 'A folder or file on that path is a link, which Cortex does not follow. Choose another path.',
  git: 'Files inside .git are not written. Choose another path.',
  folder: 'Something on that path is a file where a folder is needed, or a folder where the file goes.',
  noFile: 'This artifact is not one file, so it cannot be copied into the repository.',
  taskGone: 'Its task is archived or gone, so there is no folder to copy into.',
};

/** Asks for the path in the task's folder; resolves to the trimmed path or null. */
function askPath(proposed: string, repo: string | null): Promise<string | null> {
  let result: string | null = null;
  return modal((close) => {
    const input = h('input', { class: 'input no-translate', dir: 'ltr', value: proposed, placeholder: 'docs/name.md', 'aria-label': 'Path in the repository', spellcheck: 'false' });
    const submit = () => {
      result = input.value.trim() || null;
      close();
    };
    input.addEventListener('keydown', (e) => {
      if (e.key !== 'Enter') return;
      e.preventDefault();
      submit();
    });
    setTimeout(() => {
      input.focus();
      // The name is what people change most; the folder and extension stay selected out.
      const start = proposed.lastIndexOf('/') + 1;
      const end = proposed.lastIndexOf('.');
      input.setSelectionRange(start, end > start ? end : proposed.length);
    });
    return h(
      'div',
      { class: 'dialog-small deliverable-copy' },
      h('h2', {}, 'Copy to repository'),
      h('p', { class: 'muted' }, repo ? `The file goes into this task’s folder of ${repo}, as an uncommitted change for you to review.` : 'The file goes into this task’s folder, as an uncommitted change for you to review.'),
      input,
      h('div', { class: 'dialog-actions' }, h('button', { class: 'btn btn-secondary', on: { click: close } }, 'Cancel'), h('button', { class: 'btn btn-primary', on: { click: submit } }, 'Copy'))
    );
  }).then(() => result);
}

/**
 * "Copy to repository" for `item`: asks for the path (proposing `docs/<title>.<ext>`), asks
 * before replacing a file, copies, and says what happened. Resolves to the path written, or null.
 */
export async function copyToRepository(item: GalleryItem): Promise<string | null> {
  try {
    const proposed = await invoke<string>('chat_deliverable_path', { id: item.id });
    const path = await askPath(proposed, item.task?.repoName ?? null);
    if (!path) return null;
    let outcome = await invoke<CopyOutcome>('chat_copy_artifact_to_repo', { id: item.id, path, replace: false });
    if (outcome.kind === 'exists') {
      const replace = await confirmDialog('Replace this file?', `“${outcome.path}” is already in the task’s folder. Replace it with this artifact?`, 'Replace');
      if (!replace) return null;
      outcome = await invoke<CopyOutcome>('chat_copy_artifact_to_repo', { id: item.id, path, replace: true });
    }
    if (outcome.kind === 'refused') {
      toast(REFUSED[outcome.reason], 'error');
      return null;
    }
    if (outcome.kind === 'exists') return null;
    toast(`Copied to ${outcome.path}.`);
    return outcome.path;
  } catch (e) {
    reportError(e);
    return null;
  }
}

/** The task's deliverables, as the Changes panel's header button shows them; `reload` counts them again. */
export function deliverablesButton(conversationId: string, actions: { open: (item: GalleryItem) => void; copied: (path: string) => void }): { el: HTMLElement; reload: () => Promise<void> } {
  let items: GalleryItem[] = [];
  const count = h('span', { class: 'tab-count' }, '0');
  const btn = h('button', { type: 'button', class: 'btn btn-secondary btn-sm deliverables-btn', title: 'What the assistant made in this task: documents, diagrams and other artifacts' }, icon('grid', 14), 'Deliverables', count);
  const load = async () => {
    items = await invoke<GalleryItem[]>('chat_task_deliverables', { conversationId }).catch(() => []);
    count.textContent = String(items.length);
  };
  btn.addEventListener('click', () => {
    const list = h('div', { class: 'menu deliverables-menu' });
    const close = popover(btn, list, 'below', { focus: true });
    const row = (item: GalleryItem) => {
      const def = kindDef(item.artifactType);
      const open = h(
        'button',
        { type: 'button', class: 'menu-item deliverable-open', title: 'Open' },
        icon(def.icon, 16),
        h('span', { class: 'deliverable-title no-translate' }, item.title || 'Untitled'),
        h('small', { class: 'muted' }, def.label)
      );
      open.addEventListener('click', () => {
        close();
        actions.open(item);
      });
      const copy = item.task?.copyable ? h('button', { type: 'button', class: 'btn btn-ghost btn-sm', title: 'Write this artifact as a file in the task’s folder' }, icon('download', 12), 'Copy to repository') : null;
      copy?.addEventListener('click', async () => {
        close();
        const path = await copyToRepository(item);
        if (path) actions.copied(path);
      });
      return h('div', { class: 'deliverable-row' }, open, copy);
    };
    clear(
      list,
      h('div', { class: 'deliverables-head muted small' }, plural(items.length, { one: '{0} deliverable', other: '{0} deliverables' })),
      items.length ? items.map(row) : h('p', { class: 'muted deliverables-empty' }, 'This task has no deliverables yet. Documents and diagrams the assistant makes in its chat show here.')
    );
  });
  void load();
  return { el: btn, reload: load };
}
