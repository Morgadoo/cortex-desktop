/**
 * The Changes panel's diff with line comments: pick a line or a range by its number or from the
 * keyboard, comment, edit or remove, and send them all to the agent as one message. The model
 * (numbering, placement, storage, the message) is `review-comments.ts`; this draws it.
 */
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { toast } from '../ui/overlay';
import { iconButton } from '../ui/ui';
import { hunkAt } from './hunks';
import { json } from '../core/prefs';
import { plural } from '../core/plural';
import { state } from '../core/state';
import type { ChangesMode } from '../core/generated/ipc';
import { composer } from './composer/current';
import { queued, setQueue } from './queue';
import { send } from './send';
import { ReviewStore, commentFrom, commentLabel, numberLines, placeComments, reviewMessage, splitRows, unifiedRows, type DiffLine, type ReviewComment, type Row } from './review-comments';

/** Pending comments by conversation, on this device until sent (design D4). */
export const reviewStore = new ReviewStore(json<Record<string, ReviewComment[]>>('cortex.reviewComments', () => ({})));

export interface ReviewTarget {
  conversationId: string;
  mode: ChangesMode;
  layout: 'unified' | 'split';
  /** After a comment was added, edited or removed: the send bar counts again. */
  onChange: () => void;
  /** False where comments are not kept (the diff since a restore point): lines cannot be picked. */
  comments?: boolean;
  /** Puts one hunk back to the diff's left side; a button on each hunk header when given. */
  revertHunk?: (hunk: string[]) => void;
}

const PREFIX: Record<string, string> = { add: '+', del: '-', ctx: ' ' };
const GUTTER_TITLE = 'Comment on this line; Shift+click for a range';
let formIds = 0;

/**
 * One file's diff, commentable. `lines` is the file's part of `git diff` (null when the file is
 * no longer in it: only its comments are drawn then).
 */
export function reviewDiff(t: ReviewTarget, path: string, lines: string[] | null): HTMLElement {
  const rows: Row[] = lines ? (t.layout === 'split' ? splitRows : unifiedRows)(numberLines(lines)) : [];
  const commentable = t.comments !== false;
  const pickable = commentable ? rows.flatMap((r, i) => (r.ref ? [i] : [])) : [];
  // The keyboard's row, and the other end of a range (equal when one line is picked).
  let cursor = pickable[0] ?? -1;
  let anchor = cursor;
  /** The open form: a new comment under row `at`, or an edit of comment `editing`. */
  let form: { at: number; lo: number; hi: number } | { editing: string } | null = null;
  let rowEls: HTMLElement[] = [];
  const root = h('div', { class: `rv-diff${t.layout === 'split' ? ' split' : ''}` });

  const mine = () => reviewStore.list(t.conversationId).filter((c) => c.mode === t.mode && c.path === path);
  const range = (): [number, number] => (anchor <= cursor ? [anchor, cursor] : [cursor, anchor]);

  const paint = () => {
    const [lo, hi] = range();
    rowEls.forEach((el, i) => {
      if (!rows[i]!.ref) return;
      const on = cursor >= 0 && i >= lo && i <= hi;
      el.classList.toggle('selected', on);
      el.setAttribute('aria-selected', String(on));
      // One Tab stop per file: the row the arrows last reached.
      el.tabIndex = i === cursor ? 0 : -1;
    });
  };

  const focusRow = (i: number) => rowEls[i]?.focus();

  /** A Split column: the old file's number on the left, the new file's on the right. */
  const cell = (line: DiffLine | null, side: 'old' | 'new') =>
    h(
      'span',
      { class: `rv-cell ${line?.kind ?? 'empty'}` },
      h('span', { class: 'rv-num', title: line && PREFIX[line.kind] ? GUTTER_TITLE : undefined }, String(line?.[side] ?? '')),
      h('span', { class: 'rv-code', 'data-syntax': line && PREFIX[line.kind] ? path : undefined }, line?.text ?? '')
    );

  /** "Revert hunk" on a hunk header's row, when the panel can revert. */
  const revertButton = (row: Row) => {
    const head = row.cells.find((c) => c?.kind === 'hunk');
    const hunk = head && lines && t.revertHunk ? hunkAt(lines, head.index) : null;
    if (!hunk) return null;
    const button = h('button', { type: 'button', class: 'btn btn-ghost btn-sm rv-revert', title: 'Put these lines back as they were on the left side of the diff' }, icon('undo', 12), 'Revert hunk');
    button.addEventListener('click', () => t.revertHunk?.(hunk));
    return button;
  };

  const rowEl = (row: Row, i: number): HTMLElement => {
    const attrs = { class: 'rv-row', role: 'option', 'data-i': String(i), 'aria-selected': 'false', 'aria-disabled': row.ref && commentable ? undefined : 'true' };
    if (t.layout === 'split') {
      const [left, right] = row.cells;
      const revert = revertButton(row);
      return h('div', attrs, cell(left ?? null, 'old'), revert ? h('span', { class: 'rv-cell hunk' }, h('span', { class: 'rv-num' }), h('span', { class: 'rv-code' }, right?.text ?? ''), revert) : cell(right ?? null, 'new'));
    }
    const l = row.cells[0]!;
    const numbered = PREFIX[l.kind] !== undefined;
    return h(
      'div',
      { ...attrs, class: `rv-row ${l.kind}` },
      h('span', { class: 'rv-gutter', title: numbered ? GUTTER_TITLE : undefined }, h('span', { class: 'rv-num' }, String(l.old ?? '')), h('span', { class: 'rv-num' }, String(l.new ?? ''))),
      h('span', { class: 'rv-code', 'data-syntax': numbered ? path : undefined, 'data-prefix': 1 }, numbered ? `${PREFIX[l.kind]}${l.text}` : l.text),
      revertButton(row)
    );
  };

  const listbox = () => h('div', { class: 'rv-lines', role: 'listbox', 'aria-multiselectable': 'true', 'aria-label': `Lines of ${path}: arrow keys move, Shift extends, Enter comments` });

  const commentForm = (initial: string, label: string, done: (text: string) => void, cancel: () => void) => {
    const labelId = ['rv-form', ++formIds].join('-');
    const input = h('textarea', { class: 'input rv-input', rows: 3, placeholder: 'A change to ask for, or a question about these lines', 'aria-label': 'Your comment', 'aria-describedby': labelId });
    input.value = initial;
    const ok = h('button', { type: 'button', class: 'btn btn-primary btn-sm' }, initial ? 'Save' : 'Add comment');
    const submit = () => {
      const text = input.value.trim();
      if (text) done(text);
      else input.focus();
    };
    ok.addEventListener('click', submit);
    input.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) {
        e.preventDefault();
        submit();
      } else if (e.key === 'Escape') {
        // The form, not the whole panel.
        e.stopPropagation();
        cancel();
      }
    });
    setTimeout(() => input.focus());
    return h(
      'div',
      { class: 'rv-form' },
      h('strong', { class: 'rv-label', id: labelId }, label),
      input,
      h('div', { class: 'rv-actions' }, h('span', { class: 'muted rv-hint' }, 'Ctrl+Enter to confirm, Escape to cancel'), h('button', { type: 'button', class: 'btn btn-secondary btn-sm', on: { click: cancel } }, 'Cancel'), ok)
    );
  };

  const card = (c: ReviewComment, row: number) => {
    if (form && 'editing' in form && form.editing === c.id)
      return commentForm(
        c.text,
        commentLabel(c),
        (text) => {
          reviewStore.update(t.conversationId, c.id, text);
          closeForm(row);
        },
        () => closeForm(row)
      );
    const edit = iconButton({ icon: 'edit', title: 'Edit comment', size: 'sm' });
    edit.addEventListener('click', () => {
      form = { editing: c.id };
      render();
    });
    const remove = iconButton({ icon: 'trash', title: 'Remove comment', size: 'sm' });
    remove.addEventListener('click', () => {
      reviewStore.remove(t.conversationId, c.id);
      closeForm(row);
    });
    return h('div', { class: 'rv-comment' }, h('div', { class: 'rv-comment-head' }, icon('chat', 14), h('strong', {}, commentLabel(c)), h('span', { class: 'spacer' }), edit, remove), h('p', { class: 'rv-comment-text' }, c.text));
  };

  /** Closes the form and returns the keyboard to the row it was about (or the file's Tab stop). */
  const closeForm = (row: number) => {
    form = null;
    // The picked lines follow the keyboard back to the comment's row.
    if (row >= 0) anchor = cursor = row;
    render();
    t.onChange();
    focusRow(cursor);
  };

  const openForm = () => {
    if (cursor < 0) return;
    const [lo, hi] = range();
    form = { at: hi, lo, hi };
    render();
  };

  function render() {
    const { under, orphans } = placeComments(rows, mine());
    rowEls = [];
    const parts: HTMLElement[] = [];
    let box: HTMLElement | null = null;
    rows.forEach((row, i) => {
      if (!box) parts.push((box = listbox()));
      box.append((rowEls[i] = rowEl(row, i)));
      const thread: HTMLElement[] = (under.get(i) ?? []).map((c) => card(c, i));
      if (form && 'at' in form && form.at === i) {
        const { lo, hi } = form;
        const draft = commentFrom(rows, lo, hi, { id: crypto.randomUUID(), mode: t.mode, path, text: '' })!;
        thread.push(
          commentForm(
            '',
            commentLabel(draft),
            (text) => {
              reviewStore.add(t.conversationId, { ...draft, text });
              closeForm(i);
            },
            () => closeForm(i)
          )
        );
      }
      if (thread.length) {
        // Comments sit between the lines, outside the listbox, which holds only lines.
        parts.push(h('div', { class: 'rv-thread' }, thread));
        box = null;
      }
    });
    if (orphans.length)
      parts.push(
        h(
          'div',
          { class: 'rv-thread orphans' },
          h('p', { class: 'muted rv-note' }, lines ? 'These lines are no longer in the diff; the comments are still sent.' : 'This file is no longer in the diff; its comments are still sent.'),
          orphans.map((c) => card(c, -1))
        )
      );
    clear(root, parts);
    paint();
  }

  root.addEventListener('click', (e) => {
    const target = e.target as HTMLElement;
    const row = target.closest<HTMLElement>('.rv-row');
    // Only the line numbers pick: the code stays free to select and copy.
    if (!commentable || !row || !target.closest('.rv-num, .rv-gutter')) return;
    const i = Number(row.dataset.i);
    if (!rows[i]?.ref) return;
    if (!(e.shiftKey && anchor >= 0)) anchor = i;
    cursor = i;
    openForm();
  });

  root.addEventListener('keydown', (e) => {
    const row = (e.target as HTMLElement).closest<HTMLElement>('.rv-row');
    if (!row || e.target !== row || e.ctrlKey || e.metaKey || e.altKey) return;
    const at = pickable.indexOf(Number(row.dataset.i));
    let next: number | undefined;
    if (e.key === 'ArrowDown') next = pickable[Math.min(at + 1, pickable.length - 1)];
    else if (e.key === 'ArrowUp') next = pickable[Math.max(at - 1, 0)];
    else if (e.key === 'Home') next = pickable[0];
    else if (e.key === 'End') next = pickable[pickable.length - 1];
    else if (e.key === 'Enter' || e.key === 'c') {
      e.preventDefault();
      openForm();
      return;
    } else return;
    e.preventDefault();
    if (next === undefined) return;
    cursor = next;
    if (!e.shiftKey) anchor = next;
    paint();
    focusRow(next);
  });

  render();
  return root;
}

/**
 * The bar that counts the conversation's comments and sends them. `onSent` runs once they went
 * (or were queued), so the panel can close and show the chat.
 */
export function reviewBar(conversationId: string, onSent: () => void): { el: HTMLElement; update: () => void } {
  const count = h('span', { class: 'grow' });
  const sendBtn = h('button', { type: 'button', class: 'btn btn-primary btn-sm', title: 'Send comments to the agent' }, icon('send', 14), 'Request changes');
  const el = h('div', { class: 'rv-bar', role: 'status', hidden: true }, icon('chat', 16), count, sendBtn);
  const update = () => {
    const n = reviewStore.list(conversationId).length;
    el.hidden = n === 0;
    count.textContent = plural(n, { one: 'One comment waiting to be sent.', other: '{0} comments waiting to be sent.' });
  };
  sendBtn.addEventListener('click', async () => {
    const comments = reviewStore.list(conversationId);
    if (!comments.length) return;
    const text = reviewMessage(comments);
    const live = state.live.get(conversationId);
    if (live && !live.error) {
      // A reply is running: the comments wait in the chat's queue, as Alt+Enter would.
      setQueue(conversationId, [...(queued.get(conversationId) ?? []), text]);
      composer.renderChips();
      reviewStore.clear(conversationId);
      toast('The comments go to the agent when its current reply ends.');
      onSent();
      return;
    }
    sendBtn.setAttribute('disabled', '');
    try {
      if (!(await send(text, conversationId))) return;
      reviewStore.clear(conversationId);
      onSent();
    } finally {
      sendBtn.removeAttribute('disabled');
    }
  });
  update();
  return { el, update };
}
