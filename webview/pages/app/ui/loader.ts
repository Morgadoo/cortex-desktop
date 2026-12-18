/**
 * The activity loaders (openspec activity-loaders D1–D3): small monochrome glyphs drawn with CSS
 * (`ui/loaders.css`) and, for the Sigma mark, inline SVG. Every loop is a CSS animation on
 * transform or opacity, so the Animations levels (`:root[data-motion]`) still them without any
 * code here; the only timer is the one-second tick of the elapsed count. Which loader a state
 * shows is decided in `activity.ts`, not here.
 *
 * In the spirit of generativeloaders.com (MIT, Kasturi Khanke), which is React and framer-motion;
 * nothing of its code is used. The Sigma mark is the novo3d logo (the app's publisher).
 */
import { h } from './h';

/** The glyphs. `sigma` is the novo3d mark: brand colours, not monochrome. */
export type LoaderKind = 'glyph' | 'pulse' | 'orbit' | 'signal' | 'halo' | 'sigma';

export const LOADER_KINDS: readonly LoaderKind[] = ['glyph', 'pulse', 'orbit', 'signal', 'halo', 'sigma'];

/** How many marks each glyph is made of (the Sigma mark is SVG). */
const MARKS: Record<Exclude<LoaderKind, 'sigma'>, number> = { glyph: 9, pulse: 3, orbit: 1, signal: 4, halo: 8 };

/**
 * A loader of `kind`, `size` pixels square. Decorative: the words beside it say what happens, so
 * it is hidden from screen readers. Its box never changes size, so it cannot move the layout.
 */
export function loader(kind: LoaderKind, size = 16): HTMLElement {
  const el = h('span', { class: `ld ld-${kind}`, 'aria-hidden': 'true' });
  el.style.setProperty('--ld-size', `${size}px`);
  if (kind === 'sigma') {
    el.append(sigmaSvg(size));
    return el;
  }
  for (let i = 0; i < MARKS[kind]; i++) {
    const mark = h('i');
    // The glyph's wave runs along its diagonals; the others go one mark after another.
    mark.style.setProperty('--i', String(kind === 'glyph' ? (i % 3) + Math.floor(i / 3) : i));
    el.append(mark);
  }
  return el;
}

/** The Sigma mark's level of detail for a size: the ring and its two dots when small. */
export type SigmaDetail = 'mark' | 'medium' | 'full';

export function sigmaDetail(size: number): SigmaDetail {
  return size <= 24 ? 'mark' : size < 96 ? 'medium' : 'full';
}

const SVG = 'http://www.w3.org/2000/svg';
let sigmaIds = 0;

function svgEl<K extends keyof SVGElementTagNameMap>(tag: K, attrs: Record<string, string | number>, ...children: SVGElement[]): SVGElementTagNameMap[K] {
  const el = document.createElementNS(SVG, tag);
  for (const [key, value] of Object.entries(attrs)) el.setAttribute(key, String(value));
  el.append(...children);
  return el;
}

/** A closed ellipse as a path, from the end of its major axis, for the rings' dashes to run on. */
function ellipsePath(rx: number, ry: number): string {
  return `M ${rx} 0 A ${rx} ${ry} 0 1 1 ${-rx} 0 A ${rx} ${ry} 0 1 1 ${rx} 0 Z`;
}

/**
 * The novo3d logo ("x-graded"): a solid core ring with a soft core and glow (1σ), a dashed ring
 * whose dashes run through the rainbow (2σ), a faint dotted ring (3σ) and two dots on the outer
 * orbit, all tilted −30°. In a 48-unit box centred on the origin. The dots orbit as an ellipse is
 * a squashed circle: the outer group squashes, a group turns, and the dot turns back and
 * unsquashes, so it stays round; all of it is CSS transform, which the motion levels still.
 */
function sigmaSvg(size: number): SVGSVGElement {
  const detail = sigmaDetail(size);
  const id = `_${++sigmaIds}_`;
  const root = svgEl('svg', { viewBox: '-24 -24 48 48', width: size, height: size, class: `sg sg-${detail}` });
  const rainbow = svgEl('linearGradient', { id: `${id}r`, x1: 0, y1: 1, x2: 1, y2: 0 }, ...[0, 1, 2, 3, 4].map((n) => svgEl('stop', { offset: n / 4, class: `sg-p${n}` })));
  const core = svgEl('linearGradient', { id: `${id}c`, x1: 0, y1: 1, x2: 1, y2: 0 }, svgEl('stop', { offset: 0, class: 'sg-core-a' }), svgEl('stop', { offset: 1, class: 'sg-core-b' }));
  const glow = svgEl('radialGradient', { id: `${id}g` }, svgEl('stop', { offset: 0, class: 'sg-glow-in' }), svgEl('stop', { offset: 1, class: 'sg-glow-out' }));
  root.append(svgEl('defs', {}, rainbow, core, glow));
  const tilt = svgEl('g', { transform: 'rotate(-30)' });
  // The small mark is the ring alone, larger and bolder, so it still reads at 16 px.
  const ring = detail === 'mark' ? { rx: 11, ry: 6, width: 4 } : { rx: 7, ry: 3.8, width: 2 };
  const orbit = detail === 'mark' ? { rx: 20, ry: 10.6, dot: 3.6 } : { rx: 21, ry: 11.2, dot: 1.7 };
  if (detail !== 'mark') {
    tilt.append(svgEl('path', { d: ellipsePath(21, 11.2), class: 'sg-dotted', stroke: `url(#${id}r)`, pathLength: 100 }), svgEl('path', { d: ellipsePath(14, 7.5), class: 'sg-dashed', stroke: `url(#${id}r)`, pathLength: 100 }));
  }
  const heart = svgEl('g', { class: 'sg-heart' });
  if (detail !== 'mark') heart.append(svgEl('ellipse', { rx: 12, ry: 6.4, class: 'sg-glow', fill: `url(#${id}g)` }), svgEl('ellipse', { rx: ring.rx, ry: ring.ry, class: 'sg-core', fill: `url(#${id}c)` }));
  heart.append(svgEl('ellipse', { rx: ring.rx, ry: ring.ry, class: 'sg-ring', 'stroke-width': ring.width }));
  tilt.append(heart);
  const squash = orbit.ry / orbit.rx;
  // Teal starts at the upper right, yellow half a turn on, at the lower left.
  for (const [start, tone] of [
    [0, 'sg-dot-a'],
    [180, 'sg-dot-b'],
  ] as const) {
    const dot = svgEl('circle', { r: orbit.dot, class: tone, transform: `rotate(${-start}) scale(1 ${1 / squash})` });
    const back = svgEl('g', { class: 'sg-unspin' }, dot);
    const arm = svgEl('g', { transform: `rotate(${start}) translate(${orbit.rx} 0)` }, back);
    tilt.append(svgEl('g', { transform: `scale(1 ${squash})` }, svgEl('g', { class: 'sg-spin' }, arm)));
  }
  root.append(tilt);
  return root;
}

/** Below this, a wait needs no count: the words say enough. */
export const COUNT_AFTER_MS = 10_000;

/** "12s", "2 min 5s" (in Portuguese "12 s"): the count of a long wait. */
export function elapsedText(ms: number): string {
  const s = Math.max(0, Math.floor(ms / 1000));
  return s < 60 ? `${s}s` : `${Math.floor(s / 60)} min ${s % 60}s`;
}

/**
 * The elapsed count of a wait that began at `start` (epoch ms): empty until `after` ms have
 * passed, then "12 s", ticking each second. Tabular figures, so the width holds still.
 */
export function elapsed(start: number, after = COUNT_AFTER_MS): HTMLElement {
  const el = h('span', { class: 'ld-count' });
  el.dataset.start = String(start);
  el.dataset.after = String(after);
  tickOne(el, Date.now());
  startTicking();
  return el;
}

function tickOne(el: HTMLElement, now: number) {
  const ms = now - Number(el.dataset.start);
  const text = ms >= Number(el.dataset.after) ? elapsedText(ms) : '';
  if (el.textContent !== text) el.textContent = text;
}

let ticking = 0;

/** One timer for every count on the page; it stops when none is left and skips a hidden window. */
function startTicking() {
  if (ticking) return;
  ticking = window.setInterval(() => {
    if (document.hidden) return;
    const counts = document.querySelectorAll<HTMLElement>('.ld-count[data-start]');
    if (!counts.length) {
      window.clearInterval(ticking);
      ticking = 0;
      return;
    }
    const now = Date.now();
    for (const el of counts) tickOne(el, now);
  }, 1000);
}

/**
 * Grey placeholder shapes while a list or a gallery loads: `lines` text rows or `cards` tiles.
 * They fade in only after 300 ms (the stylesheet), so a quick load shows none. Screen readers
 * hear "Loading…" once.
 */
export function skeleton(shape: { lines: number } | { cards: number }): HTMLElement {
  const cards = 'cards' in shape;
  return h(
    'div',
    { class: cards ? 'skel-cards' : 'skel-lines', role: 'status', 'aria-label': 'Loading…' },
    Array.from({ length: cards ? shape.cards : shape.lines }, () => h('div', { class: `skel ${cards ? 'skel-card' : 'skel-line'}` }))
  );
}

/** A picture shows a grey sheen where it will be until it has loaded (or failed). */
export function waitForImage<T extends HTMLImageElement>(img: T): T {
  if (img.complete && img.naturalWidth) return img;
  img.classList.add('img-wait');
  const done = () => img.classList.remove('img-wait');
  img.addEventListener('load', done, { once: true });
  img.addEventListener('error', done, { once: true });
  return img;
}
