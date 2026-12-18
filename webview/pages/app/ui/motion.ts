/**
 * How much the interface moves, for code that animates (openspec motion-and-streaming D1, D3):
 * the level the Animations setting resolved to, read from `:root[data-motion]`
 * (theme/appearance.ts writes it), and the exit every floating surface takes before it goes.
 */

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
