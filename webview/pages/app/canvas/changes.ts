/** The changes between two versions of an artifact: a line diff and the view that shows it. */
import { h } from '../ui/h';
import { changeSummary, foldLabel } from './artifact-model';

/** Lines removed and added between two versions, in order (a longest-common-subsequence diff). */
export function lineDiff(before: string, after: string): { kind: ' ' | '-' | '+'; text: string }[] {
  const a = before.split('\n');
  const b = after.split('\n');
  // Too large to compare line by line: show the whole change as replace.
  if (a.length * b.length > 4_000_000) return [...a.map((t) => ({ kind: '-' as const, text: t })), ...b.map((t) => ({ kind: '+' as const, text: t }))];
  const n = a.length;
  const m = b.length;
  const lcs: Uint32Array[] = Array.from({ length: n + 1 }, () => new Uint32Array(m + 1));
  for (let i = n - 1; i >= 0; i--) {
    for (let j = m - 1; j >= 0; j--) lcs[i]![j] = a[i] === b[j] ? lcs[i + 1]![j + 1]! + 1 : Math.max(lcs[i + 1]![j]!, lcs[i]![j + 1]!);
  }
  const out: { kind: ' ' | '-' | '+'; text: string }[] = [];
  let i = 0;
  let j = 0;
  while (i < n && j < m) {
    if (a[i] === b[j]) {
      out.push({ kind: ' ', text: a[i]! });
      i++;
      j++;
    } else if (lcs[i + 1]![j]! >= lcs[i]![j + 1]!) out.push({ kind: '-', text: a[i++]! });
    else out.push({ kind: '+', text: b[j++]! });
  }
  while (i < n) out.push({ kind: '-', text: a[i++]! });
  while (j < m) out.push({ kind: '+', text: b[j++]! });
  return out;
}

/** The change view: added lines green, removed lines struck through, unchanged runs folded. */
export function diffView(before: string, after: string, language = ''): HTMLElement {
  const lines = lineDiff(before, after);
  const el = h('div', { class: 'canvas-diff no-translate' });
  let same: string[] = [];
  const flushSame = () => {
    if (same.length > 6) {
      same.slice(0, 2).forEach((t) => el.append(h('div', { 'data-syntax': language, class: 'diff-line same' }, t || ' ')));
      el.append(h('div', { class: 'diff-fold muted app-text' }, foldLabel(same.length - 4)));
      same.slice(-2).forEach((t) => el.append(h('div', { 'data-syntax': language, class: 'diff-line same' }, t || ' ')));
    } else same.forEach((t) => el.append(h('div', { 'data-syntax': language, class: 'diff-line same' }, t || ' ')));
    same = [];
  };
  for (const line of lines) {
    if (line.kind === ' ') {
      same.push(line.text);
      continue;
    }
    flushSame();
    el.append(h('div', { 'data-syntax': language, class: `diff-line ${line.kind === '+' ? 'added' : 'removed'}` }, line.text || ' '));
  }
  flushSame();
  const added = lines.filter((l) => l.kind === '+').length;
  const removed = lines.filter((l) => l.kind === '-').length;
  return h('div', { class: 'diff-wrap' }, h('p', { class: 'muted small diff-summary' }, changeSummary(added, removed)), el);
}
