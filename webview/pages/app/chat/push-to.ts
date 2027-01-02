/** Where a push goes, as the backend read it, and the question before it. */
import { h } from '../ui/h';
import { confirmDialog } from '../ui/overlay';
import { sentence } from '../core/i18n';

/** Does `work` once the person agreed to its addresses, null when not: until `to` has those of now, the backend answers with them and pushes nothing. */
export async function agreed<T>(work: (to: string[] | null) => Promise<T>, ask: (now: string[], again: boolean) => Promise<boolean>, to: string[] | null = null): Promise<T | null> {
  try {
    return await work(to);
  } catch (e) {
    const [mark, ...now] = String(e).split('\n').filter(Boolean);
    if (mark !== '[push-to]') throw e;
    return (await ask(now, to !== null)) ? agreed(work, ask, now) : null;
  }
}

/** What the question says when it comes again. */
export const CHANGED = 'The addresses changed since you were asked, so the branch was not sent. Any large files may already have gone to the earlier address.';
const KEPT = 'The addresses changed since you were asked. Nothing was deleted.';
/** An address without its mark, in quotation marks where white space at an end would not be seen. */
export const shown = (at: string) => at.replace(/^\t/, '').replace(/^\s.*$|^.*\s$/s, '“$&”');

/** A line for each address, in the words of `text`; one after a tab is for large files only. */
export const addressLines = (to: string[], text = '{0}') => to.map((at) => sentence(at.startsWith('\t') ? 'Large files go to: {0}' : text, h('code', { class: 'no-translate' }, h('bdi', {}, shown(at)))));

/** Asks with `lines`, then each address. */
export function askWhere(title: string, lines: string[], now: string[], again: boolean, action = 'Push', danger = false) {
  return confirmDialog(title, [...(again ? [danger ? KEPT : CHANGED] : []), ...lines, ...addressLines(now)], action, danger);
}
