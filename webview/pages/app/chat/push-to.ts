/** Where a push goes, as the backend read it, and the question before it. */
import { h } from '../ui/h';
import { confirmDialog } from '../ui/overlay';

/**
 * Does `work` once the person agreed to the addresses it pushes to; null when they said no. Where they
 * are not those in `to`, the backend sends nothing and answers with those of now, to ask (again).
 */
export async function agreed<T>(work: (to: string[] | null) => Promise<T>, ask: (now: string[], again: boolean) => Promise<boolean>, to: string[] | null = null): Promise<T | null> {
  try {
    return await work(to);
  } catch (e) {
    const [mark, ...now] = String(e).split('\n').filter(Boolean);
    if (mark !== '[push-to]') throw e;
    return (await ask(now, to !== null)) ? agreed(work, ask, now) : null;
  }
}

/** Asks with `lines`, then each address. */
export function askWhere(title: string, lines: string[], now: string[], again: boolean, action = 'Push', danger = false) {
  const said = again ? ['The addresses changed since you were asked. Nothing was sent.', ...lines] : lines;
  return confirmDialog(title, [...said, ...now.map((address) => [h('code', { class: 'no-translate' }, h('bdi', {}, address))])], action, danger);
}
