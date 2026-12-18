/**
 * Half-written Markdown in the last block of a streaming answer, healed before it is converted
 * (openspec motion-and-streaming D7), so "**impor" shows in bold instead of with its asterisks
 * and a link being typed shows its text instead of brackets and half an address. Only the block
 * still being written is healed; the saved answer is converted as it is.
 *
 * Our own small version of what `remend` (vercel/streamdown) does, for the cases this renderer
 * needs. Pure: tested in Node.
 */

/** A run of emphasis characters that opened and is not closed yet. */
interface Opener {
  char: string;
  length: number;
  at: number;
}

const SPACE = /\s/;
const WORD = /[\p{L}\p{N}]/u;

/** `block` healed: open emphasis and code closed, a link being written shown as its text. */
export function healMarkdown(block: string): string {
  // Code blocks (fenced or indented) are drawn as they are: the fence holds to the end.
  if (/^ {0,3}(```|~~~)/.test(block) || /^( {4}|\t)/.test(block)) return block;
  let text = block;
  // Inline code still open: what follows it is code, and is not healed.
  const code = openCodeSpan(text);
  let tail = '';
  if (code) {
    tail = text.slice(code.at);
    text = text.slice(0, code.at);
    tail = tail.length > code.ticks && tail.slice(code.ticks).trim() ? tail + '`'.repeat(code.ticks) : '';
  }
  // An unclosed $$ formula is left alone from there on (half a formula would flash an error).
  if ((masked(text).match(/\$\$/g)?.length ?? 0) % 2 === 1) return block;
  if (!tail) text = healLink(text);
  const open = openers(masked(text));
  // An opener with nothing after it yet is dropped; the others are closed, innermost first.
  let closers = '';
  for (const o of [...open].reverse()) {
    if (!text.slice(o.at + o.length).trim() && !tail) text = text.slice(0, o.at) + text.slice(o.at + o.length);
    else closers += o.char.repeat(o.length);
  }
  return closers ? (text + tail).trimEnd() + closers : text + tail;
}

/** Where an inline code span opens without its closing run, and that run's length. */
function openCodeSpan(text: string): { at: number; ticks: number } | null {
  const runs = [...text.matchAll(/`+/g)];
  for (let i = 0; i < runs.length; i++) {
    const run = runs[i]!;
    const close = runs.findIndex((r, j) => j > i && r[0].length === run[0].length);
    if (close < 0) return { at: run.index!, ticks: run[0].length };
    i = close;
  }
  return null;
}

/** `text` with closed code spans and formulas blanked out, so their characters are not read as emphasis. */
function masked(text: string): string {
  const blank = (m: string) => ' '.repeat(m.length);
  // Its ends stay non-blank, so a run beside it still counts as touching a word.
  const edged = (b: string) => ['x', b.slice(2), 'x'].join('');
  return text
    .replace(/(`+)[\s\S]*?\1/g, (m) => edged(blank(m)))
    .replace(/\$\$[\s\S]*?\$\$/g, (m) => edged(blank(m)))
    .replace(/\$[^$\n]+\$/g, (m) => edged(blank(m)))
    .replace(/\\[*_~`[\]]/g, 'xx');
}

/** A link or image being written at the end: the link shows its text, the image nothing yet. */
function healLink(text: string): string {
  return text
    .replace(/!\[[^\]\n]*(\]\([^)\s]*)?\]?$/, '')
    .replace(/\[([^\]\n]*)\]\([^)\s]*$/, '$1')
    .replace(/\[([^\]\n[]{2,})$/, '$1');
}

/** The emphasis runs (`*`, `_`, `~~`) still open at the end of `text`, outermost first. */
function openers(text: string): Opener[] {
  const stack: Opener[] = [];
  for (const m of text.matchAll(/\*+|_+|~+/g)) {
    const char = m[0][0]!;
    const length = Math.min(m[0].length, 3);
    if (char === '~' && m[0].length !== 2) continue;
    const at = m.index!;
    const prev = text[at - 1] ?? '';
    const next = text[at + m[0].length] ?? '';
    const inWord = WORD.test(prev) && WORD.test(next);
    // Inside a word, `_` is a letter (snake_case); `*` may close there but not open (2**10).
    if (char === '_' && inWord) continue;
    const canOpen = next !== '' && !SPACE.test(next) && !inWord;
    const canClose = prev !== '' && !SPACE.test(prev);
    const match = canClose ? findLast(stack, (o) => o.char === char) : -1;
    if (match >= 0) {
      const opener = stack[match]!;
      stack.length = match;
      // `***a**`: the closing run uses part of the opener; the rest stays open.
      if (opener.length > length) stack.push({ ...opener, length: opener.length - length });
    } else if (canOpen || next === '') stack.push({ char, length, at });
    // At the very end a run is undecided: kept as an opener with nothing after it, so it is dropped.
  }
  return stack;
}

function findLast<T>(items: T[], test: (item: T) => boolean): number {
  for (let i = items.length - 1; i >= 0; i--) if (test(items[i]!)) return i;
  return -1;
}
