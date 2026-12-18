/**
 * Light in the glass material (openspec glass-light; the look is static/styles/glass.css): the rim
 * of the composer, a menu or a dialog lights up where the pointer is nearest, and the row, card
 * or quiet button under the pointer is lit from it. One passive `pointermove` listener asks for at
 * most one animation frame, which reads the rectangles first and then writes CSS variables, so a
 * frame never lays the page out twice. Nothing runs while the pointer is still.
 *
 * Also the page-wide state the glow around the composer follows: `html.ai-working` while the
 * visible chat's answer runs (streaming or a tool), and `html.ai-paused` while the window is hidden
 * or not focused, which stops its loop where it is.
 */

/** Surfaces whose rim lights up: the composer's box, popovers (menus) and dialogs. */
export const RIM_SURFACES = '.composer-box, .popover, .modal';

/** What the pointer lights from within: sidebar rows, menu entries, cards and quiet buttons. */
export const LIGHTABLE = '.nav-link, .conv-link, .menu-item, .btn-secondary, .btn-ghost, .suggestion, .welcome-choice, .project-row, .gallery-card, .agent-card, .app-tile, .create-tile, .search-card';

/** How far from a surface, in px, its rim starts to light. */
export const REACH = 90;

/**
 * Inside a surface, how far from its edge the rim stays lit, px, fading out over the last
 * {@link INNER_FADE}. The rim's light reaches about 150 px from the pointer (glass.css), so deeper
 * in nothing shows and nothing is written: the variables inherit into the surface's content
 * (WebKit does not pass a non-inherited one to the rim's `::before`), so each write restyles it.
 */
export const INNER_REACH = 160;
export const INNER_FADE = 40;

/** The least time between two updates, ms: 30 a second are enough for a light that trails the pointer. */
export const MIN_GAP_MS = 32;

/** The class the hovered element carries while its light is drawn (glass.css). */
export const LIT = 'hover-lit';

/** A rectangle as `getBoundingClientRect` gives it. */
export interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** What the light writes to: an element's inline style and its rectangle. */
export interface LightTarget {
  getBoundingClientRect(): Box;
  style: { setProperty(name: string, value: string): void };
  classList?: { add(name: string): void; remove(name: string): void };
}

/**
 * How strongly the rim lights for a pointer at (x, y): outside, 1 on the edge down to 0 at `reach`
 * px away; inside, 1 near the edge down to 0 at {@link INNER_REACH} px from every edge.
 */
export function nearness(box: Box, x: number, y: number, reach = REACH): number {
  const dx = Math.max(box.left - x, 0, x - box.right);
  const dy = Math.max(box.top - y, 0, y - box.bottom);
  if (dx > 0 || dy > 0) return Math.max(0, 1 - Math.hypot(dx, dy) / reach);
  const edge = Math.min(x - box.left, box.right - x, y - box.top, box.bottom - y);
  return Math.min(1, Math.max(0, (INNER_REACH - edge) / INNER_FADE));
}

/** The page attributes the light depends on (`html` dataset, appearance.ts and ui/motion.ts). */
export interface LightState {
  material?: string;
  motion?: string;
  blur?: string;
  contrast?: string;
  /** `reduced` when the person or the system asked for less transparency (theme/glass-material.ts). */
  transparency?: string;
}

/**
 * Whether the pointer light may run: glass, full motion, a blur the engine draws (without
 * compositing any repaint costs a core), normal contrast and no request for less transparency.
 */
export function lightAllowed(page: LightState, reducedTransparency: boolean): boolean {
  return page.material === 'glass' && (page.motion ?? 'full') === 'full' && page.blur !== 'off' && page.contrast !== 'high' && page.transparency !== 'reduced' && !reducedTransparency;
}

/** What the light needs from the page, so it can be tested without one. */
export interface LightEnv {
  allowed(): boolean;
  surfaces(): Iterable<LightTarget>;
  frame(callback: (now: number) => void): void;
}

/** The pointer light's state: where the pointer is, what it hovers, which rims are lit. */
export class PointerLight {
  private x = -1e4;
  private y = -1e4;
  private pending = false;
  private last = -Infinity;
  private hovered: LightTarget | null = null;
  private readonly lit = new Map<LightTarget, number>();

  constructor(private readonly env: LightEnv) {}

  /** The pointer moved: one frame is asked for, however many moves come before it. */
  move(x: number, y: number) {
    this.x = x;
    this.y = y;
    if (!this.env.allowed()) return this.clear();
    this.ask();
  }

  /** The pointer entered `target` (a lightable element), or none. */
  over(target: LightTarget | null) {
    if (target === this.hovered) return;
    this.hovered?.classList?.remove(LIT);
    this.hovered = target;
    if (target && this.env.allowed()) target.classList?.add(LIT);
  }

  /** The pointer left the window: every rim goes dark. */
  leave() {
    this.x = this.y = -1e4;
    this.over(null);
    if (this.lit.size) this.ask();
  }

  private ask() {
    if (this.pending) return;
    this.pending = true;
    this.env.frame((now) => this.paint(now));
  }

  /** Reads every rectangle, then writes: never a write between two reads. */
  private paint(now: number) {
    this.pending = false;
    if (now - this.last < MIN_GAP_MS) return this.ask();
    this.last = now;
    const writes: (() => void)[] = [];
    for (const s of this.env.surfaces()) {
      const r = s.getBoundingClientRect();
      // Not drawn (display: none) or gone.
      if (r.right - r.left === 0 && r.bottom - r.top === 0) continue;
      const near = nearness(r, this.x, this.y);
      const before = this.lit.get(s) ?? 0;
      if (near === 0 && before === 0) continue;
      if (near === 0) this.lit.delete(s);
      else this.lit.set(s, near);
      const [mx, my] = [Math.round(this.x - r.left), Math.round(this.y - r.top)];
      writes.push(() => {
        s.style.setProperty('--near', near.toFixed(2));
        if (near === 0) return;
        s.style.setProperty('--mx', `${mx}px`);
        s.style.setProperty('--my', `${my}px`);
      });
    }
    const h = this.hovered;
    if (h) {
      const r = h.getBoundingClientRect();
      const [hx, hy] = [Math.round(this.x - r.left), Math.round(this.y - r.top)];
      writes.push(() => {
        h.style.setProperty('--hx', `${hx}px`);
        h.style.setProperty('--hy', `${hy}px`);
      });
    }
    for (const write of writes) write();
  }

  /** The light was turned off (theme, material, motion): nothing stays lit. */
  clear() {
    for (const s of this.lit.keys()) s.style.setProperty('--near', '0');
    this.lit.clear();
    this.over(null);
  }
}

/** Marks the page while the visible chat's answer runs; the composer's glow follows it. */
export function setAiWorking(on: boolean) {
  document.documentElement.classList.toggle('ai-working', on);
}

let installed = false;

/** Starts the pointer light and the pause on hide or blur, once per page. */
export function installGlassLight() {
  if (installed) return;
  installed = true;
  const root = document.documentElement;
  const lessTransparency = matchMedia('(prefers-reduced-transparency: reduce)');
  const light = new PointerLight({
    allowed: () => lightAllowed(root.dataset, lessTransparency.matches),
    surfaces: () => document.querySelectorAll<HTMLElement>(RIM_SURFACES),
    frame: (callback) => void requestAnimationFrame(callback),
  });
  document.addEventListener('pointermove', (e) => light.move(e.clientX, e.clientY), { passive: true });
  document.addEventListener('pointerover', (e) => light.over((e.target as Element | null)?.closest?.<HTMLElement>(LIGHTABLE) ?? null), { passive: true });
  root.addEventListener('pointerleave', () => light.leave(), { passive: true });

  // A loop that nobody sees costs the same as one they do: stop it while hidden or in the background.
  let focused = document.hasFocus();
  const paused = () => root.classList.toggle('ai-paused', document.hidden || !focused);
  window.addEventListener('blur', () => {
    focused = false;
    paused();
  });
  window.addEventListener('focus', () => {
    focused = true;
    paused();
  });
  document.addEventListener('visibilitychange', paused);
  paused();
}
