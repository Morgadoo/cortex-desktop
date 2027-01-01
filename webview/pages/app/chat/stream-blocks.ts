/**
 * What changed in a streaming answer since the last frame, so the live turn redraws only that
 * (chat/live-turn.ts). The text is cut into its top-level Markdown blocks, as the Markdown lexer
 * sees them; a frame converts again only the blocks whose source changed, normally just the last.
 * Pure functions: no window needed, so they are tested in Node.
 */
import { marked, type Token } from 'marked';
import type { Part } from '../core/api';

/** Whether `block` is a code fence that has not closed yet: it is revealed by lines. */
export function isOpenFence(block: string): boolean {
  const open = block.match(/^ {0,3}(`{3,}|~{3,})/);
  if (!open) return false;
  const fence = open[1]!;
  return !new RegExp(`\\n {0,3}${fence[0]}{${fence.length},}[ \\t]*\\n*$`).test(block.slice(open[0].length));
}

/** Math still open after the blocks so far: `$$` toggles, `\[ \]` and `\( \)` nest (ui/markdown.ts `extractMath`). */
interface MathOpen {
  dollars: number;
  brackets: number;
  parens: number;
}

function addMath(open: MathOpen, raw: string) {
  // Inline code is left alone, as `extractMath` leaves it.
  const text = raw.replace(/`[^`\n]+`/g, '');
  const count = (re: RegExp) => text.match(re)?.length ?? 0;
  open.dollars = (open.dollars + count(/\$\$/g)) % 2;
  open.brackets = Math.max(0, open.brackets + count(/\\\[/g) - count(/\\\]/g));
  open.parens = Math.max(0, open.parens + count(/\\\(/g) - count(/\\\)/g));
}

/** Whether a block has a line that is only `:::`, which closes a writing block. */
function closesWriting(raw: string): boolean {
  return /(?:^|\n):::[ \t]*(?:\n|$)/.test(raw);
}

/** Whether a block opens a `:::writing` block that it does not close (ui/markdown.ts `extractWriting`). */
function opensWriting(raw: string): boolean {
  if (!raw.startsWith(':::writing')) return false;
  const line = raw.indexOf('\n');
  return line < 0 || !closesWriting(raw.slice(line + 1));
}

/**
 * The top-level blocks of `text`, as source text; joined they give `text` back. Blank lines go
 * with the block before them. Blocks the renderer treats as one unit stay one: math between `$$`
 * (or `\[ \]`, `\( \)`) across a blank line, and a `:::writing` block to its closing line. An
 * unclosed code fence is already one block to the end of the text.
 */
export function splitBlocks(text: string): string[] {
  if (!text) return [];
  let tokens: Token[];
  try {
    tokens = marked.lexer(text);
  } catch {
    return [text];
  }
  const raws: { raw: string; code: boolean }[] = [];
  let at = 0;
  for (const t of tokens) {
    // The lexer may rewrite a piece's source (an empty list item "- " ends as "-\n"): from the
    // first piece that is not the text, the rest of the text is one block.
    if (!text.startsWith(t.raw, at)) {
      raws.push({ raw: text.slice(at), code: false });
      at = text.length;
      break;
    }
    const last = raws[raws.length - 1];
    if (t.type === 'space' && last) last.raw += t.raw;
    else raws.push({ raw: t.raw, code: t.type === 'code' });
    at += t.raw.length;
  }
  if (at < text.length) raws.push({ raw: text.slice(at), code: false });
  const out: string[] = [];
  const math: MathOpen = { dollars: 0, brackets: 0, parens: 0 };
  let writing = false;
  for (const { raw, code } of raws) {
    const open = writing || math.dollars > 0 || math.brackets > 0 || math.parens > 0;
    if (open && out.length) out[out.length - 1] += raw;
    else out.push(raw);
    if (writing) writing = !closesWriting(raw);
    else writing = opensWriting(raw);
    // Math inside code is not math.
    if (!code) addMath(math, raw);
  }
  return out;
}

/**
 * The blocks of `text`, which extends the text the blocks `prev` came from: only the last of
 * `prev` can have changed (a block ends where the next one starts), so the lexer runs again from
 * its start, not over the whole answer. Anything else (an edited text) is cut again in full.
 */
export function extendBlocks(prev: readonly string[], prevText: string, text: string): string[] {
  if (prev.length === 0 || !text.startsWith(prevText)) return splitBlocks(text);
  const kept = prev.slice(0, -1);
  const offset = prevText.length - prev[prev.length - 1]!.length;
  return [...kept, ...splitBlocks(text.slice(offset))];
}

/** How many leading blocks two cuts share: those need not be drawn again. */
export function diffBlocks(prev: readonly string[], next: readonly string[]): { keep: number } {
  let keep = 0;
  while (keep < prev.length && keep < next.length && prev[keep] === next[keep]) keep++;
  return { keep };
}

/**
 * A cheap fingerprint of what a live part shows: when it is the same as at the last frame, the
 * part's element is kept. `seconds` is the step's shown duration (it ticks while it runs) and
 * `extra` anything else the part's drawing reads (a delegated run's sub-agent progress). Keys are
 * joined arrays, not template literals, which the interface's string catalog would list.
 */
export function partKey(part: Part, seconds: string, extra = ''): string {
  switch (part.kind) {
    case 'text':
    case 'reasoning':
    case 'notice':
    case 'draft':
      return [part.kind, part.text.length, seconds].join(':');
    case 'tool':
      return ['tool', part.callId, part.name, JSON.stringify(part.arguments).length, part.output === null ? '-' : part.output.length, part.isError, seconds, extra].join(':');
    case 'image':
      return ['image', part.data.length].join(':');
  }
}
