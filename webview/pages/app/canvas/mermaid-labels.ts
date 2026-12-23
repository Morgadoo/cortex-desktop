/**
 * Mends the one mistake that most often breaks a whole flowchart: a label holding brackets, such
 * as `A[m[i][j]]` or `A[[0,1],[2,3]]`, which Mermaid reads as more shapes. The label is quoted and
 * nothing else changes. Only for a diagram Mermaid has already refused (the diagram frame), and
 * only where the label's ends are certain: brackets that balance, no quotation mark of its own,
 * and one reading of the shape.
 */

const CLOSER: Record<string, string> = { '[': ']', '(': ')', '{': '}' };
/** The shapes written with two characters on each side, as `opener + closer`. */
const DOUBLE = ['[[]]', '[()]', '(())', '([])', '{{}}', '[//]', '[\\\\]', '[/\\]', '[\\/]'];
const NOT_NODES = /^\s*(%%|classDef\b|class\b|style\b|linkStyle\b|click\b|direction\b|accTitle\b|accDescr\b)/;
const ID = /[\p{L}\p{N}_]/u;

/** Where the bracket opened at `from` closes, or -1 when the line does not balance. */
function closing(line: string, from: number): number {
  const open: string[] = [];
  for (let i = from; i < line.length; i++) {
    const c = line.charAt(i);
    const close = CLOSER[c];
    if (close) open.push(close);
    else if (c === ']' || c === ')' || c === '}') {
      if (open.pop() !== c) return -1;
      if (!open.length) return i;
    }
  }
  return -1;
}

/** What closes the bracket `c` opens, or an empty string when it opens none. */
const closer = (c: string) => CLOSER[c] ?? '';

/** The label quoted, or null when it needs none or cannot be quoted safely. */
function quoted(label: string): string | null {
  return /[[\](){}|]/.test(label) && !label.includes('"') ? `"${label}"` : null;
}

/** The node whose shape opens at `at`: what to write for it and where it ends. */
function node(line: string, at: number): { text: string; end: number } | null {
  const end = closing(line, at);
  if (end < 0 || /^[\p{L}\p{N}_"([{]/u.test(line.slice(end + 1))) return null;
  let width = 1;
  const pair = line.slice(at, at + 2) + line.slice(end - 1, end + 1);
  // Two characters a side only when they close together: `[(a) + (b)]` is a plain box.
  if (end - at >= 3 && DOUBLE.includes(pair) && (!closer(line.charAt(at + 1)) || closing(line, at + 1) === end - 1)) width = 2;
  const label = line.slice(at + width, end - width + 1);
  // `[[[1,0],[0,1]]]`: a matrix in a box, or its rows in a double box. Not ours to choose.
  if (width === 2 && line[at] === line[at + 1] && label.startsWith(line.charAt(at)) && label.endsWith(closer(line.charAt(at)))) return null;
  const inner = quoted(label.trim());
  const text = inner === null ? line.slice(at, end + 1) : line.slice(at, at + width) + inner + line.slice(end - width + 1, end + 1);
  return { text, end };
}

function mendLine(line: string): string {
  if (NOT_NODES.test(line)) return line;
  let out = '';
  let i = 0;
  const keep = (to: number) => {
    out += line.slice(i, to);
    i = to;
  };
  while (i < line.length) {
    const c = line.charAt(i);
    // Text written inside a link, `-- like [this] -->`, is Mermaid's own to read.
    const link = /^(--(?![->ox])|==(?![=>ox])|-\.(?=\s))/.exec(line.slice(i));
    if (c === '"') {
      const close = line.indexOf('"', i + 1);
      keep(close < 0 ? line.length : close + 1);
    } else if (link && line[i - 1] !== link[0].charAt(0)) {
      const close = line.indexOf(link[0] === '-.' ? '.-' : link[0], i + 2);
      keep(close < 0 ? i + 2 : close + 2);
    } else if (c === '|' && /[->=.ox]\s*$/.test(out)) {
      const close = line.indexOf('|', i + 1);
      const inner = close < 0 ? null : quoted(line.slice(i + 1, close));
      if (inner === null) keep(close < 0 ? i + 1 : close + 1);
      else {
        out += `|${inner}|`;
        i = close + 1;
      }
    } else if (closer(c) && ID.test(line[i - 1] ?? '')) {
      const found = node(line, i);
      if (!found) keep(line.length);
      else {
        out += found.text;
        i = found.end + 1;
      }
    } else keep(i + 1);
  }
  return out;
}

/** The flowchart with its bracketed labels quoted; any other diagram as it came. */
export function quoteLabels(code: string): string {
  const body = code.replace(/^\s*---\n[\s\S]*?\n---\n/, '').replace(/%%\{[\s\S]*?\}%%/g, '');
  const first = body.split('\n').find((line) => line.trim() && !line.trim().startsWith('%%'));
  if (!/^\s*(flowchart|graph)\b/.test(first ?? '')) return code;
  return code.split('\n').map(mendLine).join('\n');
}
