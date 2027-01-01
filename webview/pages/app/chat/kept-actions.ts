/** The buttons under a message stay while the same message is drawn again: one replaced between a press and its release loses the click. What the message says is drawn anew. */
import type { Turn } from '../core/api';
import { arrange, h } from '../ui/h';
import { KeptRow } from '../ui/kept-row';
import { asShown } from './shown';

type Controls = Parameters<KeptRow['update']>[0];
const drawn = new WeakMap<Element, { message: string; row: KeptRow; focus?: HTMLElement; draw?: () => void }>();

/** Draws only the buttons of the message that `button` is under, after it changed what one of them shows. */
export const drawActions = (button: Element) => drawn.get(button.closest('.turn')!)?.draw?.();

/**
 * `el`, the new drawing of `turn`, with its buttons; or `last`, the drawing before it at the same place,
 * with what `el` says, when that is the same message: then its place, time and text are the same, and a
 * listener may hold those. Without `controls` the buttons are hidden, and a press on them goes on.
 */
export function withActions(last: HTMLElement | undefined, el: HTMLElement, turn: Turn, name: string, controls: (row: HTMLElement) => Controls | null): HTMLElement {
  const message = JSON.stringify([turn.role, asShown(turn)]);
  const before = last && drawn.get(last);
  // An editor puts the row out of its message.
  const same = before?.message === message && before.row.el.parentElement === last;
  const kept: typeof before = same ? before : { message, row: new KeptRow(h('div')) };
  kept.draw = () => kept.row.update(controls(kept.row.el) ?? {});
  const [shown, row] = [same ? last! : el, kept.row.el];
  drawn.set(shown, kept);
  shown.className = el.className;
  arrange(shown, [...el.children, row]);
  const now = controls(row);
  const at = document.activeElement as HTMLElement;
  row.className = now ? name : 'hidden';
  if (now) {
    kept.row.update(now);
    // Back to the button that had the keyboard when they were hidden, unless the person went on elsewhere.
    if (at === document.body) kept.focus?.focus({ preventScroll: true });
    kept.focus = undefined;
  } else if (row.contains(at)) kept.focus = at; // The browser drops it, and Tab goes on from there.
  return shown;
}
