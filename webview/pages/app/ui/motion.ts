/**
 * How much the interface moves, for code that animates (openspec motion-and-streaming D1, D3):
 * the level the Animations setting resolved to, read from `:root[data-motion]`
 * (theme/appearance.ts writes it), and the exit every floating surface takes before it goes.
 */

import { icon } from './icons';

/** The applied level: Automático has already become one of these. */
export type Motion = 'full' | 'reduced' | 'off';

/** The level in force now; full when the page has not set one (the small windows, tests). */
export function motion(): Motion {
  const level = typeof document === 'undefined' ? undefined : document.documentElement.dataset.motion;
  return level === 'reduced' || level === 'off' ? level : 'full';
}

/** How a scroll the person asked for moves: gliding only with full motion. */
export function scrollBehavior(): ScrollBehavior {
  return motion() === 'full' ? 'smooth' : 'auto';
}

/** The longest an exit may take before the element is removed anyway (the exit token is 120 ms). */
const EXIT_SAFETY_MS = 250;

/**
 * Removes `el` after its exit animation (`.leaving` in the stylesheet), at once when motion is
 * off. A missed `animationend` (the element hidden, the window in the background) cannot keep it:
 * it goes after {@link EXIT_SAFETY_MS} in any case. `done` runs once, when it is gone.
 */
export function leave(el: Element, done?: () => void): void {
  if (el.classList.contains('leaving')) return;
  let finished = false;
  const finish = () => {
    if (finished) return;
    finished = true;
    el.remove();
    done?.();
  };
  if (motion() === 'off' || !el.isConnected) {
    finish();
    return;
  }
  el.classList.add('leaving');
  el.addEventListener('animationend', (e) => e.target === el && finish());
  setTimeout(finish, EXIT_SAFETY_MS);
}

/** How long a copy button shows that it copied. */
const COPIED_MS = 1500;
const restoring = new WeakMap<HTMLElement, { children: Node[]; label: string | null; timer: number }>();

/**
 * A copy button says it copied: its icon turns into a check (and its word, when it has one, into
 * "Copied"), for 1.5 s, then it is as it was. A second click within that time restarts the wait.
 * The name screen readers hear says "Copied" meanwhile; no toast.
 */
export function showCopied(button: HTMLElement, size: number) {
  const before = restoring.get(button);
  if (before) window.clearTimeout(before.timer);
  const saved = before ?? { children: [...button.childNodes], label: button.getAttribute('aria-label'), timer: 0 };
  const worded = saved.children.some((n) => n.nodeType === Node.TEXT_NODE && n.textContent?.trim());
  const word = 'Copied';
  button.replaceChildren(icon('check', size), ...(worded ? [word] : []));
  button.classList.add('copied');
  button.setAttribute('aria-label', word);
  saved.timer = window.setTimeout(() => {
    restoring.delete(button);
    button.replaceChildren(...saved.children);
    button.classList.remove('copied');
    if (saved.label === null) button.removeAttribute('aria-label');
    else button.setAttribute('aria-label', saved.label);
  }, COPIED_MS);
  restoring.set(button, saved);
}
