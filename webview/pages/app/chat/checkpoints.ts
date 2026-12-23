/**
 * Restore points of a code task in the Changes panel (R3.6): the list with each point's time and
 * the turn it was made before, making one by hand, "Go back here", and putting a file or one hunk
 * back to the left side of the diff shown. Every change asks first and is undoable: the backend
 * makes a point of the current files before it, which the toast names.
 */
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { confirmDialog, toast } from '../ui/overlay';
import { invoke, attempted } from '../core/call';
import { CODE_FAILURES } from './code-failures';
import { daysAgo, timeLabel } from '../core/clock';
import type { ChangesMode, Checkpoint, Made, RevertTo } from '../core/generated/ipc';

export const listPoints = (conversationId: string) => invoke<Checkpoint[]>('chat_checkpoint_list', { conversationId });

const UNDO_NOTE = 'A restore point of the current files is made first, so you can undo this.';

/** Says what was done and which point undoes it. */
function undoToast(made: Made) {
  toast(`Done. To undo, go back to restore point ${made.checkpoint.n}.`);
}

/** A point of the files as they are now; false when it failed (already shown). */
export async function createPoint(conversationId: string): Promise<boolean> {
  try {
    const made = await attempted(invoke<Made>('chat_checkpoint_create', { conversationId }), CODE_FAILURES.makePoint);
    toast(made.created ? `Restore point ${made.checkpoint.n} made.` : `Nothing changed since restore point ${made.checkpoint.n}.`);
    return true;
  } catch {
    return false;
  }
}

/** "Go back here", after a confirmation. */
export async function goBack(conversationId: string, point: Checkpoint): Promise<boolean> {
  const ok = await confirmDialog('Go back to this restore point?', [`The task's files become what they were at restore point ${point.n}. Commits and the chat stay as they are.`, UNDO_NOTE], 'Go back here');
  if (!ok) return false;
  try {
    undoToast(await attempted(invoke<Made>('chat_checkpoint_restore', { conversationId, n: point.n }), CODE_FAILURES.goBack));
    return true;
  } catch {
    return false;
  }
}

/** What a file or hunk goes back to in each panel mode. */
export function revertTarget(mode: ChangesMode, point: number | null): RevertTo | null {
  if (mode === 'uncommitted') return { kind: 'head' };
  if (mode === 'branch') return { kind: 'base' };
  return point === null ? null : { kind: 'point', n: point };
}

function fileQuestion(path: string, to: RevertTo): string {
  if (to.kind === 'head') return `Discard the uncommitted changes to ${path}?`;
  if (to.kind === 'base') return `Put ${path} back as it was when the branch started?`;
  return `Put ${path} back as it was at restore point ${to.n}?`;
}

/** One file back to the left side of the diff, after a confirmation. */
export async function revertFile(conversationId: string, path: string, to: RevertTo): Promise<boolean> {
  if (!(await confirmDialog(fileQuestion(path, to), UNDO_NOTE, 'Revert file'))) return false;
  try {
    undoToast(await attempted(invoke<Made>('chat_code_revert_file', { conversationId, path, to }), CODE_FAILURES.revert));
    return true;
  } catch {
    return false;
  }
}

/** One hunk, as the panel shows it, back to the left side of the diff, after a confirmation. */
export async function revertHunk(conversationId: string, path: string, to: RevertTo, hunk: string[]): Promise<boolean> {
  if (!(await confirmDialog(`Revert this part of ${path}?`, UNDO_NOTE, 'Revert hunk'))) return false;
  try {
    undoToast(await attempted(invoke<Made>('chat_code_revert_hunk', { conversationId, path, to, hunk: hunk.join('\n') }), CODE_FAILURES.revert));
    return true;
  } catch {
    return false;
  }
}

/** What a point was made before, in the list. */
function pointLabel(p: Checkpoint): string {
  if (p.kind === 'turn' && p.turn !== null) return `Before turn ${p.turn}`;
  if (p.kind === 'undo') return 'Before going back or reverting';
  return 'Made by hand';
}

export interface PointsListOptions {
  conversationId: string;
  points: Checkpoint[];
  selected: number | null;
  onSelect: (n: number) => void;
  /** After going back or making a point: the panel loads again. */
  onChanged: () => void;
}

/** The left column in "Restore points" mode: "Create restore point" and the points, newest first. */
export function pointsList(o: PointsListOptions): HTMLElement {
  const create = h('button', { type: 'button', class: 'btn btn-secondary btn-sm' }, icon('plus', 14), 'Create restore point');
  create.addEventListener('click', async () => {
    create.setAttribute('disabled', '');
    if (await createPoint(o.conversationId)) o.onChanged();
    create.removeAttribute('disabled');
  });
  const rows = o.points.map((p) => {
    const back = h('button', { type: 'button', class: 'btn btn-ghost btn-sm cp-back', title: "Make the task's files what they were at this point" }, icon('undo', 12), 'Go back here');
    back.addEventListener('click', async (e) => {
      e.stopPropagation();
      if (await goBack(o.conversationId, p)) o.onChanged();
    });
    const row = h(
      'div',
      { class: `cp-row${p.n === o.selected ? ' active' : ''}`, role: 'button', tabindex: 0, 'aria-pressed': String(p.n === o.selected) },
      h('div', { class: 'cp-head' }, h('span', { class: 'cp-n' }, `#${p.n}`), h('strong', { class: 'grow' }, pointLabel(p))),
      h('div', { class: 'cp-meta' }, h('span', {}, timeLabel(p.at)), h('span', { class: 'muted' }, daysAgo(p.at)), p.conversation && p.conversation !== o.conversationId ? h('span', { class: 'muted' }, 'Another chat of this task') : null),
      back
    );
    const pick = () => o.onSelect(p.n);
    row.addEventListener('click', pick);
    row.addEventListener('keydown', (e) => {
      if ((e.key === 'Enter' || e.key === ' ') && e.target === row) {
        e.preventDefault();
        pick();
      }
    });
    return row;
  });
  return h('div', { class: 'cp-list' }, h('div', { class: 'commit-box' }, create), rows.length ? rows : h('p', { class: 'muted diff-note' }, 'No restore points yet. One is made before each turn in which the agent edits files.'));
}
