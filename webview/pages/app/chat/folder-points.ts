/**
 * Going back in the folder of a Code chat that is not a task (change `code-folder-restore-point`):
 * the list of the chat's restore points, what going back would do, path by path, and doing it. A
 * task has its own points in the Changes panel (`checkpoints.ts`).
 */
import { call, invoke, reportError, shown } from '../core/call';
import { daysAgo, timeLabel } from '../core/clock';
import { fileSize } from '../core/format';
import type { FolderDoubt, FolderPlan, FolderPoint, WentBack } from '../core/generated/ipc';
import { formatNumber } from '../core/locale';
import { plural } from '../core/plural';
import { state } from '../core/state';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { confirmDialog, modal, toast } from '../ui/overlay';
import { button, dialogActions, emptyState, iconButton, modalHeader } from '../ui/ui';
import { counted, planRows, type PlanRow } from './folder-plan';
import { CHANGED_SINCE } from './folder-refusals';

/** Rows drawn at once: a folder can have thousands. */
const PAGE = 200;

/** A chat, and the folder added to it that is meant; without one, its own Code folder. */
interface Of {
  id: string;
  added: string | undefined;
}

export function openFolderPoints(id: string, folder: string, added?: string): Promise<void> {
  return modal((close) => {
    const body = h('div', { class: 'fp-body' });
    void showList({ id, added }, body);
    return h('div', { class: 'dialog-small fp-dialog' }, modalHeader('Restore points', close, { flush: true }), h('p', { class: 'muted no-translate fp-folder' }, folder), body);
  });
}

async function showList(of: Of, body: HTMLElement): Promise<void> {
  let points: FolderPoint[];
  try {
    points = await call<FolderPoint[]>('chat_folder_points', { ...of });
  } catch {
    clear(body, h('p', { class: 'muted' }, 'The restore points could not be read. Nothing in the folder changed.'), button({ label: 'Try again', onClick: () => void showList(of, body) }));
    return;
  }
  if (!points.length) {
    clear(body, emptyState('clock', 'No restore points yet', 'Cortex saves what a request changes in this folder, so that you can go back. The first point appears after a request that changes something.'));
    return;
  }
  const rows = points.map((point) => pointRow(of, point, body));
  clear(body, h('p', { class: 'muted' }, 'Going back undoes a request and the later ones of this chat. You see what it does before anything changes.'), h('ul', { class: 'fp-list' }, rows));
}

function pointRow(of: Of, point: FolderPoint, body: HTMLElement): HTMLElement {
  const label = point.request === null ? 'Before going back' : `Before request ${formatNumber(point.request)}`;
  const remove = async () => {
    const ok = await confirmDialog('Delete this restore point?', 'The files in the folder stay as they are. What this request changed can no longer be put back.', 'Delete');
    if (!ok) return;
    await call('chat_folder_point_delete', { ...of, n: point.n }).catch(shown);
    await showList(of, body);
  };
  return h(
    'li',
    { class: 'fp-point' },
    h(
      'div',
      { class: 'fp-about' },
      h('strong', {}, label),
      h(
        'div',
        { class: 'cp-meta muted' },
        h('span', {}, timeLabel(point.at)),
        h('span', {}, daysAgo(point.at)),
        h('span', {}, plural(point.paths, { one: '{0} change', other: '{0} changes' })),
        h('span', { class: 'no-translate' }, fileSize(point.bytes))
      )
    ),
    button({ size: 'sm', icon: 'undo', label: 'Go back…', onClick: () => void showPlan(of, point, body) }),
    iconButton({ icon: 'trash', size: 'sm', title: 'Delete restore point', onClick: () => void remove() })
  );
}

function doubtText(doubt: FolderDoubt): string {
  if (doubt.kind === 'changed') return 'Changed since, by you or another program';
  if (doubt.kind === 'notKnown') return 'Cortex closed before it knew what the request left';
  const title = state.conversations.find((c) => c.id === doubt.chat)?.title;
  return title ? `Also changed by the chat “${title}”` : 'Also changed by another chat';
}

const WILL: Record<PlanRow['change'], string> = {
  restored: 'Earlier contents',
  returned: 'Comes back',
  removed: 'Is removed',
  renamed: 'Earlier name',
  movedAway: 'Earlier name',
  lost: 'Not kept',
};

/** The paths of one group, each with its box, a page at a time. */
function pathList(rows: readonly PlanRow[], picked: Set<PlanRow>, changed: () => void): HTMLElement {
  const list = h('ul', { class: 'fp-paths' });
  const draw = (row: PlanRow) => {
    const box = h('input', { type: 'checkbox', checked: picked.has(row) });
    box.addEventListener('change', () => {
      if (box.checked) picked.add(row);
      else picked.delete(row);
      changed();
    });
    const name = row.to === null ? row.path : `${row.path} → ${row.to}`;
    return h(
      'li',
      {},
      h(
        'label',
        { class: 'fp-path' },
        box,
        h('span', { class: 'fp-name' }, h('span', { class: 'no-translate', dir: 'auto', title: name }, name), row.doubt ? h('small', { class: 'muted' }, doubtText(row.doubt)) : null),
        h('small', { class: 'muted' }, WILL[row.change])
      )
    );
  };
  let drawn = 0;
  const more = button({ size: 'sm', variant: 'subtle', onClick: () => next() });
  const next = () => {
    list.append(...rows.slice(drawn, drawn + PAGE).map(draw));
    drawn = Math.min(drawn + PAGE, rows.length);
    more.hidden = drawn === rows.length;
    more.textContent = `Show ${formatNumber(rows.length - drawn)} more`;
  };
  next();
  return h('div', {}, list, more);
}

/** What will happen, in the words of the picked rows. */
function summary(picked: ReadonlySet<PlanRow>): string[] {
  const n = counted(picked);
  return [
    n.restored ? plural(n.restored, { one: '{0} file gets its earlier contents.', other: '{0} files get their earlier contents.' }) : '',
    n.returned ? plural(n.returned, { one: '{0} file comes back.', other: '{0} files come back.' }) : '',
    n.renamed ? plural(n.renamed, { one: '{0} file gets its earlier name.', other: '{0} files get their earlier names.' }) : '',
    n.removed ? plural(n.removed, { one: '{0} new file is removed.', other: '{0} new files are removed.' }) : '',
  ].filter(Boolean);
}

async function showPlan(of: Of, point: FolderPoint, body: HTMLElement): Promise<void> {
  clear(body, h('p', { class: 'muted shimmer' }, 'Looking at the folder…'));
  let plan: FolderPlan;
  try {
    plan = await call<FolderPlan>('chat_folder_plan', { ...of, before: point.n });
  } catch {
    await showList(of, body);
    return;
  }
  const back = button({ label: 'Back to the list', onClick: () => void showList(of, body) });
  if (plan.damaged) {
    clear(body, h('p', {}, 'A copy that is needed is missing or damaged, so nothing was put back.'), dialogActions(back));
    return;
  }
  const { sure, doubtful, lost } = planRows(plan.lines);
  if (!sure.length && !doubtful.length && !lost.length) {
    clear(body, h('p', {}, 'The folder is already as it was then.'), dialogActions(back));
    return;
  }
  const picked = new Set(sure);
  const will = h('div', { class: 'fp-will', role: 'status' });
  const go = button({ variant: 'primary', icon: 'undo', label: 'Go back', onClick: () => void run() });
  const said = () => {
    const words = summary(picked);
    clear(will, words.length ? words.map((text) => h('p', {}, text)) : h('p', {}, 'Nothing is picked, so nothing changes.'));
    go.disabled = picked.size === 0;
  };
  const run = async () => {
    go.disabled = true;
    try {
      const done = await invoke<WentBack>('chat_folder_go_back', { ...of, before: point.n, picked: [...picked].flatMap((row) => row.picks) });
      toast(
        done.notDone.length
          ? plural(done.notDone.length, { one: 'The folder went back, but {0} file stayed as it was.', other: 'The folder went back, but {0} files stayed as they were.' })
          : 'The folder went back. The newest restore point undoes this.',
        done.notDone.length ? 'error' : undefined
      );
      await showList(of, body);
    } catch (e) {
      reportError(e);
      // What was seen is no longer so: show how it is now.
      if (String(e).includes(CHANGED_SINCE)) await showPlan(of, point, body);
      else said();
    }
  };
  const names = (list: readonly string[]) => h('span', { class: 'no-translate' }, list.slice(0, 5).join(', ') + (list.length > 5 ? '…' : ''));
  said();
  clear(
    body,
    will,
    sure.length ? h('section', {}, h('h3', {}, 'Changed by this chat'), pathList(sure, picked, said)) : null,
    doubtful.length ? h('section', {}, h('h3', {}, 'Left as they are, unless you pick them'), pathList(doubtful, picked, said)) : null,
    lost.length ? h('p', { class: 'fp-note' }, icon('info', 15), h('span', {}, 'Too big or not readable then, so there is no copy:', ' ', names(lost))) : null,
    plan.unseen ? h('p', { class: 'fp-note' }, icon('info', 15), h('span', {}, 'Commands ran while the folder could not be saved. What they changed is not in this list.')) : null,
    plan.leftOut.length ? h('p', { class: 'fp-note' }, icon('info', 15), h('span', {}, 'Folders that were not saved:', ' ', names(plan.leftOut))) : null,
    h('p', { class: 'muted' }, 'What is there now is saved first, so you can undo this.'),
    dialogActions(back, go)
  );
}
