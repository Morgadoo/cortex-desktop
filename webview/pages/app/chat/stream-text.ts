/**
 * A text part while it streams (openspec motion-and-streaming D4–D7, D9): the received text is
 * shown at the pace of `RevealPacer`, one Markdown block after another; only the blocks that
 * changed are converted again (stream-blocks.ts), plain words added to a paragraph are appended
 * without converting anything, the last block is healed of half-written Markdown, new words fade
 * in and keep fading across a redraw, and a quiet dot shows when the model pauses.
 */
import { perfLag } from '../core/perf';
import { h } from '../ui/h';
import { LONG_CODE, lineCount, openFenceCode, showWriting } from '../ui/long-code';
import { markdown } from '../ui/markdown';
import { motion } from '../ui/motion';
import { healMarkdown } from './heal-markdown';
import { hidePseudoCalls } from './pseudo-calls';
import { RevealPacer } from './reveal-pacer';
import { diffBlocks, extendBlocks, isOpenFence } from './stream-blocks';

/** The fade of new text (--dur-text); a growth older than this needs no span. */
const FADE_MS = 400;
/** The model has sent nothing for this long mid-answer: the waiting dot shows. */
const WAIT_MS = 800;
/** Characters that may start Markdown, an entity, an autolink or a citation: such an addition is converted. */
const MARKUP = /[\n*_`[\]()<>\\$~|#!:@/&]/;

/** A growth of the drawn text: how many characters, and when they were first drawn. */
interface Born {
  chars: number;
  at: number;
}

/**
 * The blocks always end the element, so redrawing from block `k` is: remove everything from
 * block `k`'s first node on, append anew.
 */
export class StreamText {
  readonly el = h('div', { class: 'markdown' });
  /** The text drawn, which the pacer may keep behind the text received. */
  private text = '';
  private blocks: string[] = [];
  /** The first node each block drew, or null when it drew nothing. */
  private starts: (Node | null)[] = [];
  /** The last block was drawn healed, which differs from its source. */
  private healed = false;
  private readonly pacer: RevealPacer;
  private born: Born[] = [];
  private received = 0;
  private grewAt = 0;
  private dot: HTMLElement | null = null;
  private waitTimer: number | undefined;

  /**
   * `wake` asks for a frame: the waiting dot's time has come. `seen` is how much of the text was
   * on screen before this drew it: it is there from the start, neither typed nor faded in again.
   */
  constructor(
    private readonly wake: () => void,
    private readonly seen = 0,
    private readonly sources?: () => ReadonlySet<string>
  ) {
    this.pacer = new RevealPacer(seen);
  }

  /**
   * Shows `full`, the text received so far, as far as the pacer lets it. `tail` is whether this
   * part is the end of a reply still streaming. Returns whether some text is still to show: the
   * caller asks for another frame.
   */
  update(full: string, tail: boolean, now = performance.now()): boolean {
    const text = hidePseudoCalls(full);
    if (text.length !== this.received) {
      this.received = text.length;
      this.grewAt = now;
    }
    const level = motion();
    const lines = isOpenFence(this.blocks[this.blocks.length - 1] ?? '');
    const shown = this.pacer.next(text, now, { done: !tail, motion: level, lines });
    perfLag(this.pacer.behind(now));
    this.dot?.remove();
    this.draw(text.slice(0, shown), tail, now, level === 'full' && !(this.seen && !this.text));
    const pending = this.pacer.pending(text);
    this.waiting(tail && !pending, now);
    return pending;
  }

  private draw(text: string, tail: boolean, now: number, fade: boolean) {
    this.el.classList.toggle('streaming', tail);
    if (text === this.text) return;
    const grew = text.startsWith(this.text);
    const next = extendBlocks(this.blocks, this.text, text);
    let { keep } = diffBlocks(this.blocks, next);
    // A block drawn healed is drawn again from its own source once another follows it.
    if (this.healed) keep = Math.min(keep, this.blocks.length - 1);
    if (!grew) this.born = [];
    if (grew && (this.append(next, keep, tail, now, fade) || this.writeCode(next, keep, tail, text))) return;
    const first = this.starts.slice(keep).find((n) => n !== null);
    let removed = 0;
    if (first) {
      while (first.nextSibling) {
        removed += textLength(first.nextSibling);
        first.nextSibling.remove();
      }
      removed += textLength(first);
      first.parentNode?.removeChild(first);
    }
    this.starts.length = keep;
    this.healed = false;
    const added: Node[] = [];
    next.slice(keep).forEach((block, i) => {
      const last = keep + i === next.length - 1;
      const source = tail && last ? healMarkdown(block) : block;
      if (last) this.healed = source !== block;
      const nodes = [...markdown(source, { openFence: tail && last && isOpenFence(block), fold: true, sources: this.sources }).childNodes];
      this.starts.push(nodes[0] ?? null);
      added.push(...nodes);
    });
    this.el.append(...added);
    const drawn = added.reduce((n, node) => n + textLength(node), 0);
    if (fade && tail && grew) {
      this.grow(drawn - removed, now);
      wrapFresh(added, this.born, now);
    }
    this.text = text;
    this.blocks = next;
  }

  /**
   * The fast path: plain words added to the paragraph that ends the text are appended to it as
   * they are, without converting anything. Returns false when the addition needs converting.
   */
  private append(next: string[], keep: number, tail: boolean, now: number, fade: boolean): boolean {
    const last = this.blocks.length - 1;
    if (!tail || this.healed || last < 0 || next.length !== this.blocks.length || keep !== last) return false;
    const before = this.blocks[last]!;
    const after = next[last]!;
    const added = after.slice(before.length);
    if (!after.startsWith(before) || !added || MARKUP.test(added) || before.endsWith('\n') || /www\./i.test(before.slice(-8) + added)) return false;
    const p = this.starts[last];
    if (!(p instanceof HTMLParagraphElement) || p !== this.el.lastChild) return false;
    const end = p.lastChild;
    if (!(end instanceof Text || (end instanceof HTMLElement && end.classList.contains('fresh')))) return false;
    // A space at the end of the source is dropped from the paragraph: it comes back before the word.
    const space = /\s$/.test(before) && !/\s$/.test(p.textContent ?? '') ? ' ' : '';
    const words = space + added;
    // Only spaces: nothing to fade, and not counted (textLength).
    const fades = fade && Boolean(words.trim());
    p.append(fades ? h('span', { class: 'fresh' }, words) : document.createTextNode(words));
    if (fades) this.grow(words.length, now);
    this.text = this.text + added;
    this.blocks = next;
    return true;
  }

  /** More of a long code block that is still open: its last lines and their count are patched. */
  private writeCode(next: string[], keep: number, tail: boolean, text: string): boolean {
    const last = this.blocks.length - 1;
    if (!tail || last < 0 || next.length !== this.blocks.length || keep !== last || !isOpenFence(next[last]!)) return false;
    const block = this.starts[last];
    const code = openFenceCode(next[last]!);
    if (!(block instanceof HTMLElement) || !block.classList.contains('writing') || lineCount(code) <= LONG_CODE) return false;
    showWriting(block, code);
    this.text = text;
    this.blocks = next;
    return true;
  }

  /** Records `chars` new drawn characters, and forgets growths whose fade has ended. */
  private grow(chars: number, now: number) {
    if (chars > 0) this.born.push({ chars, at: now });
    this.born = this.born.filter((b) => now - b.at < FADE_MS);
  }

  /** The waiting dot after the last word, while the model has paused for a while. */
  private waiting(caughtUp: boolean, now: number) {
    clearTimeout(this.waitTimer);
    if (!caughtUp || !this.text) return;
    const quiet = now - this.grewAt;
    if (quiet < WAIT_MS) {
      this.waitTimer = window.setTimeout(this.wake, WAIT_MS - quiet + 16);
      return;
    }
    this.dot ??= h('span', { class: 'stream-wait', 'aria-hidden': 'true' });
    lastInline(this.el).append(this.dot);
  }
}

/** Where an inline mark after the last word goes: the last paragraph, item or heading, else the end. */
function lastInline(root: HTMLElement): HTMLElement {
  let at = root.lastElementChild;
  while (at && /^(UL|OL|BLOCKQUOTE)$/.test(at.tagName)) at = at.lastElementChild;
  return at && /^(P|LI|H[1-6])$/.test(at.tagName) ? (at as HTMLElement) : root;
}

/**
 * The length of the text under `node`, without the text nodes that are only whitespace: the
 * line ends Markdown puts between blocks, which are there before and after a redraw and would
 * shift every fade by a character.
 */
function textLength(node: Node): number {
  if (node instanceof Text) return node.data.trim() ? node.data.length : 0;
  let n = 0;
  const walker = document.createTreeWalker(node, NodeFilter.SHOW_TEXT);
  for (let t = walker.nextNode(); t; t = walker.nextNode()) if ((t as Text).data.trim()) n += (t as Text).data.length;
  return n;
}

/**
 * Wraps the newest characters under `roots` in fading spans again after a redraw, from the end
 * backwards: each growth in `born` (newest last) gets a span whose negative delay is its age, so
 * its fade goes on where it was. Code, `pre` and formulas count but never fade.
 */
function wrapFresh(roots: Node[], born: Born[], now: number) {
  if (!born.length) return;
  const nodes: Text[] = [];
  for (const root of roots) {
    if (root instanceof Text) nodes.push(root);
    else {
      const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
      for (let n = walker.nextNode(); n; n = walker.nextNode()) nodes.push(n as Text);
    }
  }
  let k = born.length - 1;
  let left = born[k]!.chars;
  for (let i = nodes.length - 1; i >= 0 && k >= 0; i--) {
    const node = nodes[i]!;
    // The line ends between blocks are not counted in a growth (textLength).
    if (!node.data.trim()) continue;
    const still = Boolean(node.parentElement?.closest('pre, code, .katex, .code-head'));
    // The node's characters not given to a growth yet: always its first `rest`, as tails split off.
    let rest = node.data.length;
    while (k >= 0 && rest > 0) {
      const take = Math.min(left, rest);
      if (!still) {
        const piece = node.splitText(rest - take);
        const span = h('span', { class: 'fresh', style: { 'animation-delay': [-Math.round(now - born[k]!.at), 'ms'].join('') } });
        piece.replaceWith(span);
        span.append(piece);
      }
      rest -= take;
      left -= take;
      if (left === 0 && --k >= 0) left = born[k]!.chars;
    }
  }
}
