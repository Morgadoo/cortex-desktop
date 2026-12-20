/** Enhance visible code after rendering. Only original text slices ever enter the DOM. */
import type { CodeHighlight, HighlightBlock } from '../core/generated/ipc';
import { highlightCode } from '../core/prefs';
import { h } from './h';

export function paintCode(el: HTMLElement, source: string, prefix: number, { tokens }: CodeHighlight) {
  if (!tokens.length || el.textContent !== source) return;
  const children: (string | HTMLElement)[] = [];
  let at = 0;
  for (const [start, end, kind] of tokens) {
    const from = prefix + start;
    const to = prefix + end;
    if (from < at || to <= from || to > source.length) return;
    if (from > at) children.push(source.slice(at, from));
    children.push(h('span', { class: `hl-${kind}` }, source.slice(from, to)));
    at = to;
  }
  if (at < source.length) children.push(source.slice(at));
  el.replaceChildren(...children);
}

let reset: (() => void) | undefined;
export function refreshHighlights() {
  reset?.();
}

type Batch = (blocks: HighlightBlock[]) => Promise<CodeHighlight[]>;

export function observeHighlights(batch: Batch) {
  const selector = '[data-syntax]';
  const pending = new Set<HTMLElement>();
  let generation = 0;
  let busy = false;
  let timer: number | undefined;
  const schedule = () => {
    if (!busy && pending.size && timer === undefined) timer = window.setTimeout(flush, 40);
  };
  const visible = new IntersectionObserver((entries) => {
    for (const entry of entries) {
      const el = entry.target as HTMLElement;
      if (entry.isIntersecting) pending.add(el);
      else pending.delete(el);
    }
    schedule();
  });
  async function flush() {
    timer = undefined;
    const current = generation;
    const jobs = [];
    let size = 0;
    for (const el of pending) {
      pending.delete(el);
      visible.unobserve(el);
      const source = el.textContent ?? '';
      const language = el.dataset.syntax;
      if (!el.isConnected || !language || !source.trim() || source.length > 204800) continue;
      const prefix = Number(el.dataset.prefix ?? 0);
      jobs.push({ el, source, prefix, block: { language, code: source.slice(prefix) } });
      size += source.length;
      if (jobs.length >= 128 || size >= 204800) break;
    }
    if (!jobs.length) return;
    busy = true;
    try {
      const results = await batch(jobs.map((job) => job.block));
      if (generation !== current) return;
      for (const [i, { el, source, prefix }] of jobs.entries()) {
        const result = results[i];
        if (el.isConnected && result) paintCode(el, source, prefix, result);
      }
    } catch {
      // The plain rendering already has all actions and the complete text.
    } finally {
      busy = false;
      schedule();
    }
  }
  function visit(node: Node, action: (el: HTMLElement) => void) {
    if (!(node instanceof HTMLElement) || node.className.startsWith('hl-')) return;
    if (node.matches(selector)) action(node);
    node.querySelectorAll<HTMLElement>(selector).forEach(action);
  }
  const watch = (el: HTMLElement) => visible.observe(el);
  const mutations = new MutationObserver((records) => {
    for (const record of records) {
      for (const node of record.removedNodes)
        visit(node, (el) => {
          pending.delete(el);
          visible.unobserve(el);
        });
      for (const node of record.addedNodes) visit(node, watch);
    }
  });
  reset = () => {
    generation++;
    mutations.disconnect();
    visible.disconnect();
    pending.clear();
    if (highlightCode.get()) {
      mutations.observe(document.documentElement, { childList: true, subtree: true });
      visit(document.documentElement, watch);
    } else {
      visit(document.documentElement, (el) => {
        if (el.querySelector('span[class^="hl-"]')) el.replaceChildren(el.textContent ?? '');
      });
    }
  };
  reset();
}
