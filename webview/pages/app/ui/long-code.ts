/**
 * A long code block in a reply. While it is written only its last lines show, under a line that
 * counts them; once it is whole it is folded to its first lines, and opens on a click.
 */
import { plural } from '../core/plural';
import { h } from './h';

/** Lines a block shows before it is long, and the lines it keeps in view while it is written. */
export const LONG_CODE = 14;

const WRITTEN = { one: '{0} line', other: '{0} lines' };
const SHOW_ALL = { one: 'Show all {0} line', other: 'Show all {0} lines' };

/** How many lines `code` has; the line end after the last one begins no other. */
export function lineCount(code: string): number {
  return code ? code.replace(/\n$/, '').split('\n').length : 0;
}

/** The end of `code`, as much as shows while it is written. */
export function lastLines(code: string): string {
  return code.replace(/\n$/, '').split('\n').slice(-LONG_CODE).join('\n');
}

/** The code of a Markdown block that is a fence not closed yet: all after its first line. */
export function openFenceCode(block: string): string {
  const line = block.indexOf('\n');
  return line < 0 ? '' : block.slice(line + 1);
}

/** Blocks the person opened, by their code, so that drawing the reply again keeps them open. */
const opened = new Set<string>();

/** Folds a whole block to its first lines, with a button under it. */
export function foldLongCode(block: HTMLElement, code: string) {
  const lines = lineCount(code);
  if (lines <= LONG_CODE) return;
  const toggle = h('button', { class: 'code-fold app-text', type: 'button' });
  const show = () => {
    const open = opened.has(code);
    block.classList.toggle('folded', !open);
    toggle.setAttribute('aria-expanded', String(open));
    toggle.textContent = open ? 'Show less' : plural(lines, SHOW_ALL);
  };
  toggle.addEventListener('click', () => {
    if (!opened.delete(code)) opened.add(code);
    show();
    // Folded from far down, the block would be left above the view.
    if (!opened.has(code)) block.scrollIntoView({ block: 'nearest' });
  });
  block.append(toggle);
  show();
}

/** Shows a block that is still written by its end. Patched in place, so its line keeps its animation. */
export function showWriting(block: HTMLElement, code: string) {
  const lines = lineCount(code);
  if (lines <= LONG_CODE) return;
  const shown = block.querySelector('pre > code');
  if (shown) shown.textContent = lastLines(code);
  let count = block.querySelector<HTMLElement>('.code-writing > .code-lines');
  if (!count) {
    count = h('span', { class: 'code-lines app-text' });
    block.classList.add('writing');
    block.querySelector('.code-actions')?.replaceWith(h('span', { class: 'code-writing' }, h('span', { class: 'app-text shimmer' }, 'Writing code…'), count));
  }
  count.textContent = plural(lines, WRITTEN);
}
