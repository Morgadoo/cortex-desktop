/**
 * Comments on lines of a Code chat's diff, kept until the user sends them to the agent: the
 * numbered lines and rows the Changes panel draws, which row each comment belongs under, the
 * per-conversation store and the one message that carries them. No DOM here, so all of it is
 * tested in Node (`review-comments.test.ts`); `review-diff.ts` draws it.
 */
import type { Pref } from '../core/prefs';
import type { ChangesMode } from '../core/generated/ipc';

export type LineKind = 'hunk' | 'add' | 'del' | 'ctx' | 'note';

/** One line of a file's diff, with its number in the old file, the new file, or both. */
export interface DiffLine {
  /** Position in the file's diff, which orders lines picked from Split's two columns. */
  index: number;
  kind: LineKind;
  /** The line without its `+`, `-` or space; a hunk header or note as it is. */
  text: string;
  old: number | null;
  new: number | null;
}

/** A line by its number: removed lines in the old file, the rest in the file as it is now. */
export interface LineRef {
  side: 'old' | 'new';
  n: number;
}

/**
 * What one gutter click or arrow key picks. Unified: one line in `cells[0]`. Split: the old line
 * left and the new right (either may be missing). `ref` is null for rows that cannot be picked.
 */
export interface Row {
  cells: (DiffLine | null)[];
  lines: DiffLine[];
  ref: LineRef | null;
}

/** Numbers each line of one file's diff (as `changes.ts` cuts it) from its hunk headers. */
export function numberLines(lines: string[]): DiffLine[] {
  let old = 0;
  let next = 0;
  return lines.map((line, index) => {
    const hunk = line.match(/^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@/);
    if (hunk) {
      old = Number(hunk[1]);
      next = Number(hunk[2]);
      return { index, kind: 'hunk', text: line, old: null, new: null };
    }
    if (line.startsWith('+')) return { index, kind: 'add', text: line.slice(1), old: null, new: next++ };
    if (line.startsWith('-')) return { index, kind: 'del', text: line.slice(1), old: old++, new: null };
    if (line.startsWith(' ')) return { index, kind: 'ctx', text: line.slice(1), old: old++, new: next++ };
    // `\ No newline at end of file`, and the empty line after the last hunk.
    return { index, kind: 'note', text: line, old: null, new: null };
  });
}

/** A line's own reference; null for hunk headers and notes. */
export function refOf(line: DiffLine): LineRef | null {
  if (line.kind === 'del') return { side: 'old', n: line.old! };
  if (line.kind === 'add' || line.kind === 'ctx') return { side: 'new', n: line.new! };
  return null;
}

const sameRef = (a: LineRef | null, b: LineRef) => a !== null && a.side === b.side && a.n === b.n;

export function unifiedRows(lines: DiffLine[]): Row[] {
  return lines.filter((l) => !(l.kind === 'note' && l.text === '')).map((l) => ({ cells: [l], lines: [l], ref: refOf(l) }));
}

/** Side by side, removals paired with the additions that replace them, as `splitDiffLines` does. */
export function splitRows(lines: DiffLine[]): Row[] {
  const rows: Row[] = [];
  let removed: DiffLine[] = [];
  let added: DiffLine[] = [];
  const flush = () => {
    for (let i = 0; i < Math.max(removed.length, added.length); i++) {
      const left = removed[i] ?? null;
      const right = added[i] ?? null;
      rows.push({ cells: [left, right], lines: [left, right].filter((l): l is DiffLine => l !== null), ref: refOf((right ?? left)!) });
    }
    removed = [];
    added = [];
  };
  for (const l of lines) {
    if (l.kind === 'del') removed.push(l);
    else if (l.kind === 'add') added.push(l);
    else {
      flush();
      if (l.kind === 'note' && l.text === '') continue;
      rows.push({ cells: [l, l], lines: [l], ref: refOf(l) });
    }
  }
  flush();
  return rows;
}

export interface ReviewComment {
  id: string;
  /** The panel mode it was written in: line numbers differ between the two, so it shows only there. */
  mode: ChangesMode;
  path: string;
  /** The selection's last line: the comment shows under it. */
  at: LineRef;
  /** First and last new-file numbers of the added and context lines, and old-file numbers of the removed ones. */
  lines: { new: [number, number] | null; old: [number, number] | null };
  /** The selected lines as diff lines (`+x`, `-y`, ` z`). */
  code: string[];
  text: string;
}

const PREFIX: Partial<Record<LineKind, string>> = { add: '+', del: '-', ctx: ' ' };

/** A comment on rows `from` to `to` (either order) of one file; null when none of them can be picked. */
export function commentFrom(rows: Row[], from: number, to: number, base: Pick<ReviewComment, 'id' | 'mode' | 'path' | 'text'>): ReviewComment | null {
  const [lo, hi] = from <= to ? [from, to] : [to, from];
  const picked = rows.slice(lo, hi + 1);
  const at = [...picked].reverse().find((r) => r.ref)?.ref;
  if (!at) return null;
  const seen = new Set<number>();
  const lines = picked
    .flatMap((r) => r.lines)
    .filter((l) => refOf(l) && !seen.has(l.index) && seen.add(l.index))
    .sort((a, b) => a.index - b.index);
  const range = (ns: number[]): [number, number] | null => (ns.length ? [Math.min(...ns), Math.max(...ns)] : null);
  return {
    ...base,
    at,
    lines: { new: range(lines.filter((l) => l.kind !== 'del').map((l) => l.new!)), old: range(lines.filter((l) => l.kind === 'del').map((l) => l.old!)) },
    code: lines.map((l) => `${PREFIX[l.kind]}${l.text}`),
  };
}

/** For each row index, the comments shown under it; the rest no longer have their line in the diff. */
export function placeComments(rows: Row[], comments: ReviewComment[]): { under: Map<number, ReviewComment[]>; orphans: ReviewComment[] } {
  const under = new Map<number, ReviewComment[]>();
  const orphans: ReviewComment[] = [];
  for (const c of comments) {
    const i = rows.findIndex((r) => r.lines.some((l) => sameRef(refOf(l), c.at)));
    if (i < 0) orphans.push(c);
    else under.set(i, [...(under.get(i) ?? []), c]);
  }
  return { under, orphans };
}

/** The lines a comment is about, as the panel shows them. */
export function commentLabel(c: ReviewComment): string {
  const [a, b] = c.lines.new ?? c.lines.old ?? [c.at.n, c.at.n];
  if (c.lines.new) return a === b ? `Line ${a}` : `Lines ${a}–${b}`;
  return a === b ? `Removed line ${a}` : `Removed lines ${a}–${b}`;
}

/** Where a comment's lines start, for ordering. */
const firstLine = (c: ReviewComment) => c.lines.new?.[0] ?? c.lines.old?.[0] ?? c.at.n;

/** Code lines a comment quotes at most; a large range must not crowd out the other comments. */
export const MAX_CODE_LINES = 40;

/** The code blocks' language: diff lines, so a reader colours the + and - lines. */
const LANG = 'diff';

/**
 * The one chat message that carries the comments: for each, in file and line order, the path,
 * the lines in words, the code as a `diff` block and the comment as typed. Fixed English, like
 * the composer's other directives, since it is written for the model.
 */
export function reviewMessage(comments: ReviewComment[]): string {
  const sorted = [...comments].sort((a, b) => (a.path === b.path ? firstLine(a) - firstLine(b) : a.path < b.path ? -1 : 1));
  const parts = sorted.map((c, i) => {
    const [a, b] = c.lines.new ?? c.lines.old ?? [c.at.n, c.at.n];
    const where = c.lines.new ? (a === b ? `line ${a}` : `lines ${a}–${b}`) : a === b ? `removed line ${a} (old file)` : `removed lines ${a}–${b} (old file)`;
    const code = c.code.length > MAX_CODE_LINES ? [...c.code.slice(0, MAX_CODE_LINES), `… ${c.code.length - MAX_CODE_LINES} more lines`] : c.code;
    // One backtick longer than any run in the code, so a fence in it cannot close the block.
    const longest = Math.max(0, ...code.map((l) => Math.max(0, ...(l.match(/`+/g) ?? []).map((run) => run.length))));
    const fence = '`'.repeat(Math.max(3, longest + 1));
    return [`${i + 1}. \`${c.path}\`, ${where}`, fence.concat(LANG), ...code, fence, c.text.trim()].join('\n');
  });
  return `Review comments on the changes. Address each one in the code; where a comment asks a question, answer it.\n\n${parts.join('\n\n')}`;
}

/** Conversations whose comments are kept at most; the oldest go first. */
const MAX_CONVERSATIONS = 50;

/**
 * Each conversation's pending comments, on this device. Reads once from `pref` and keeps a copy,
 * so comments last the session even when storage refuses them.
 */
export class ReviewStore {
  private all: Record<string, ReviewComment[]> | null = null;

  constructor(private readonly pref: Pref<Record<string, ReviewComment[]>>) {}

  private load(): Record<string, ReviewComment[]> {
    if (!this.all) {
      const saved = this.pref.get();
      this.all = {};
      for (const [id, list] of Object.entries(saved ?? {})) if (Array.isArray(list) && list.length) this.all[id] = list;
    }
    return this.all;
  }

  private save(conversationId: string, list: ReviewComment[]) {
    const all = this.load();
    delete all[conversationId];
    // Re-inserted last: the most recently touched conversation is the last to be dropped.
    if (list.length) all[conversationId] = list;
    const ids = Object.keys(all);
    for (const id of ids.slice(0, Math.max(0, ids.length - MAX_CONVERSATIONS))) delete all[id];
    this.pref.set(all);
  }

  list(conversationId: string): ReviewComment[] {
    return this.load()[conversationId] ?? [];
  }

  add(conversationId: string, comment: ReviewComment) {
    this.save(conversationId, [...this.list(conversationId), comment]);
  }

  update(conversationId: string, id: string, text: string) {
    this.save(
      conversationId,
      this.list(conversationId).map((c) => (c.id === id ? { ...c, text } : c))
    );
  }

  remove(conversationId: string, id: string) {
    this.save(
      conversationId,
      this.list(conversationId).filter((c) => c.id !== id)
    );
  }

  clear(conversationId: string) {
    this.save(conversationId, []);
  }
}

/** Keep each file in one warning even when several tasks overlap. */
export function overlapGroups(items: readonly { files: string[]; title: string }[]) {
  const files = new Map<string, Set<string>>();
  for (const item of items)
    for (const path of item.files) {
      const names = files.get(path) ?? new Set<string>();
      names.add(item.title);
      files.set(path, names);
    }
  const groups = new Map<string, string[]>();
  for (const [path, names] of files) {
    const title = [...names].join(', ');
    const paths = groups.get(title) ?? [];
    paths.push(path);
    groups.set(title, paths);
  }
  return [...groups].map(([title, files]) => ({ title, files }));
}
