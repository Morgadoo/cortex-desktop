/** What Run printed under the code of a reply, kept while the window is open: a new drawing of the block takes the pressed button and its output from the old one. */
import type { Conversation, Turn } from '../core/api';

/** The newest finished runs are kept, up to this many and this much text, counted at each press. One that goes on always stays. */
const MOST = 50;
const MOST_TEXT = 1_000_000;

/** `from`: the first message of a reply that streams. The saved reply that has this message takes its runs over. */
type Reply = { chat: string; id: string; place?: string; from: number };
type Block = { reply: Reply; source: string; nth: number; button: Element };
const blocks = new WeakMap<Element, Block>();
let kept: Block[] = [];
const outputOf = (block: Block) => block.button.closest('.code-block')?.querySelector('.run-output');

/** By the time of its question, as an index moves when an earlier message is deleted; by its place once another version is shown, which takes the time away. */
export function savedReply(c: Pick<Conversation, 'id' | 'turns' | 'versions'>, turn: Turn): Reply {
  // A message just sent is the last one, and has -1 for its index until it is saved.
  const asked = c.turns.filter((t) => t.role === 'user' && t.index >= 0 && t.index < turn.index).pop();
  const at = asked?.index ?? 0;
  const versions = (from: number) => c.versions.filter((v) => v.current && v.from >= from && v.from <= at + 1).map((v) => [v.from - at, v.current]);
  const text = asked?.parts.map((p) => (p.kind === 'text' ? p.text : ''));
  return { chat: c.id, id: asked?.time ? JSON.stringify([asked.time, versions(at)]) : '', place: JSON.stringify([at, text, versions(0)]), from: -1 };
}
const same = (a: Reply, b: Reply) => (a.id && b.id ? a.id === b.id : a.place === b.place);

/** Puts the kept runs of `reply` under its blocks in `el`, and keeps the next ones. `messages`: those of a saved reply. */
export function keepRuns(el: ParentNode, reply: Reply, messages: number[] = []) {
  // What an earlier reply left while it streamed, and no saved one took over, is not the next one's.
  if (reply.from >= 0) kept = kept.filter((k) => k.reply.chat !== reply.chat || k.reply.from < 0 || k.reply.id === reply.id);
  const seen = new Map<string, number>();
  for (const button of el.querySelectorAll('.code-actions > button[data-run]')) {
    const pre = button.closest('.code-block')!.querySelector('pre')!;
    const source = blocks.get(button)?.source ?? `${button.getAttribute('data-run')} ${pre.textContent}`;
    const nth = seen.get(source) ?? 0;
    seen.set(source, nth + 1);
    if (blocks.has(button)) continue;
    const before = kept.find((k) => k.reply.chat === reply.chat && k.source === source && k.nth === nth && (same(k.reply, reply) || messages.includes(k.reply.from)));
    const output = before && outputOf(before);
    if (output) {
      before.reply = reply;
      pre.after(output);
      button.replaceWith(before.button);
      continue;
    }
    const block = { reply, source, nth, button };
    blocks.set(button, block);
    button.addEventListener('click', () => {
      let [count, text] = [0, 0];
      const fits = (k: Block) => k.button.hasAttribute('disabled') || (++count <= MOST && (text += k.source.length + (outputOf(k)?.textContent ?? '').length) <= MOST_TEXT);
      kept = [block, ...kept.filter((k) => k !== block && outputOf(k))].filter(fits);
    });
  }
}
