/**
 * The activity loaders (openspec activity-loaders D1–D3), all monochrome: they draw in
 * `currentColor`, so they follow the theme and the accent the person chose.
 *
 * Five are motion-design loops in inline SVG on the novo3d mark's ellipse (tilted −30°, flattened
 * to 52 %), drawn by one shared clock (`requestAnimationFrame`) that runs only while one of them
 * is on screen, the window is visible and the Animations level is full: Deriva (the default),
 * Órbita, Sincronia, Matriz and Sigma, each on a loop of 2 to 4 s. The bars of speech are
 * CSS (`ui/loaders.css`). At 24 px or less each SVG loader has a simpler build: fewer dots,
 * bolder strokes.
 *
 * With Animations reduced or off, the SVG loaders show one still frame (`REST`). Which loader a
 * state shows is decided in `activity.ts`, not here. In the spirit of generativeloaders.com
 * (MIT, Kasturi Khanke); nothing of its code is used.
 */
import { h } from './h';

/** The SVG loaders, which the Indicator style setting offers. */
export type SvgLoaderKind = 'orbit' | 'sync' | 'matrix' | 'drift' | 'sigma';
/** Every loader: the SVG ones, and the CSS bars of speech. */
export type LoaderKind = SvgLoaderKind | 'signal';

/** The SVG loaders, Deriva (the default) first. */
export const LOADER_KINDS: readonly SvgLoaderKind[] = ['drift', 'orbit', 'sync', 'matrix', 'sigma'];

/** How many bars the CSS loader is made of. */
const MARKS: Record<Exclude<LoaderKind, SvgLoaderKind>, number> = { signal: 4 };

/** At this size or less a loader uses its simpler build. */
export const SMALL_PX = 24;

/**
 * A loader of `kind`, `size` pixels square. Decorative: the words beside it say what happens, so
 * it is hidden from screen readers. Its box never changes size, so it cannot move the layout.
 */
export function loader(kind: LoaderKind, size = 16): HTMLElement {
  const el = h('span', { class: `ld ld-${kind}`, 'aria-hidden': 'true' });
  el.style.setProperty('--ld-size', `${size}px`);
  if (kind in BUILD) {
    const svg = svgEl('svg', { viewBox: '-1.15 -1.15 2.3 2.3', width: size, height: size });
    const loop = BUILD[kind as SvgLoaderKind](svg, size <= SMALL_PX);
    el.append(svg);
    animate(el, loop);
    return el;
  }
  for (let i = 0; i < MARKS[kind as keyof typeof MARKS]; i++) {
    const mark = h('i');
    mark.style.setProperty('--i', String(i));
    el.append(mark);
  }
  return el;
}

const SVG = 'http://www.w3.org/2000/svg';

function svgEl<K extends keyof SVGElementTagNameMap>(tag: K, attrs: Record<string, string | number>, parent?: Element): SVGElementTagNameMap[K] {
  const el = document.createElementNS(SVG, tag);
  for (const [key, value] of Object.entries(attrs)) el.setAttribute(key, String(value));
  parent?.append(el);
  return el;
}

const TAU = Math.PI * 2;
/** The mark's ellipse: tilted −30°, its minor axis 52 % of the major. */
const TILT = (-30 * Math.PI) / 180;
const FLAT = 0.52;
const COS = Math.cos(TILT);
const SIN = Math.sin(TILT);

/** easeInOutCubic. */
export function ease(x: number): number {
  return x < 0.5 ? 4 * x * x * x : 1 - (-2 * x + 2) ** 3 / 2;
}

function clamp(x: number): number {
  return Math.max(0, Math.min(1, x));
}

/** The point at angle `a` on the tilted ellipse of radius `r`, in a −1…1 box. */
export function onEllipse(a: number, r: number, flat = FLAT): [number, number] {
  const x = r * Math.cos(a);
  const y = r * flat * Math.sin(a);
  return [x * COS - y * SIN, x * SIN + y * COS];
}

function ellipsePath(r: number, flat = FLAT): string {
  const points: string[] = [];
  for (let i = 0; i <= 64; i++)
    points.push(
      onEllipse((i / 64) * TAU, r, flat)
        .map((v) => v.toFixed(4))
        .join(' ')
    );
  return 'M'.concat(points.join('L'), 'Z');
}

/** Three decimals are below a pixel at any size the app draws. */
function set(el: Element, name: string, value: number) {
  el.setAttribute(name, value.toFixed(3));
}

/** A loop: draws the loader at `t` seconds. */
type Loop = (t: number) => void;

/** Each loop's period in seconds: all at much the same pace, 2 to 4 s. */
export const PERIOD: Record<SvgLoaderKind, number> = { orbit: 1.8, sync: 3.2, matrix: 2, drift: 4, sigma: 3 };

/** The still frame of each loop, for reduced and off: a pose that still reads as "working". */
export const REST: Record<SvgLoaderKind, number> = { orbit: 0.55, sync: 1.1, matrix: 0.35, drift: 1.9, sigma: 0.4 };

const BUILD: Record<SvgLoaderKind, (svg: SVGSVGElement, small: boolean) => Loop> = {
  /** Orbit and dot pulse: a comet runs round the dotted ellipse; the centre swells as it passes in front. */
  orbit(svg, small) {
    const n = small ? 7 : 12;
    const dots = Array.from({ length: n }, (_, i) => {
      const a = (i / n) * TAU;
      // Small: rounder and wider, so the ring still reads as one at 16 px.
      const [x, y] = small ? onEllipse(a, 0.94, 0.62) : onEllipse(a, 0.86);
      return { a, el: svgEl('circle', { cx: x.toFixed(3), cy: y.toFixed(3), fill: 'currentColor' }, svg), depth: 0.82 + 0.18 * Math.sin(a) };
    });
    const core = svgEl('circle', { cx: 0, cy: 0, fill: 'currentColor' }, svg);
    const period = PERIOD.orbit;
    return (t) => {
      const head = ((t / period) % 1) * TAU;
      for (const d of dots) {
        const lag = ((((head - d.a) % TAU) + TAU) % TAU) / TAU;
        const b = Math.max(0, 1 - lag * 1.7);
        set(d.el, 'r', ((small ? 0.13 : 0.06) + (small ? 0.15 : 0.07) * b) * d.depth);
        set(d.el, 'opacity', (small ? 0.28 : 0.18) + (small ? 0.72 : 0.82) * b);
      }
      const front = 0.5 + 0.5 * Math.sin(head);
      set(core, 'r', (small ? 0.22 : 0.13) * (1 + 0.18 * front));
      set(core, 'opacity', 0.35 + 0.5 * front);
    };
  },
  /**
   * Sincronia contínua (Vortex): bodies at 3, 2 and 1 turns a cycle, each at a constant speed, so
   * none ever stops; they line up in passing at the end of each cycle, and the loop has no seam.
   */
  sync(svg, small) {
    const rings = small ? [0.5, 0.92] : [0.36, 0.64, 0.92];
    const laps = small ? [2, 1] : [3, 2, 1];
    for (const r of rings) svgEl('path', { d: ellipsePath(r), fill: 'none', stroke: 'currentColor', 'stroke-width': small ? 0.1 : 0.045, opacity: small ? 0.35 : 0.22 }, svg);
    const dots = rings.map((r, j) => ({ r, laps: laps[j] ?? 1, el: svgEl('circle', { fill: 'currentColor', r: small ? 0.2 : 0.1 }, svg) }));
    svgEl('circle', { fill: 'currentColor', r: small ? 0.13 : 0.08, opacity: 0.9 }, svg);
    const period = PERIOD.sync;
    return (t) => {
      const u = (t / period) % 1;
      for (const d of dots) {
        const [x, y] = onEllipse(d.laps * u * TAU, d.r);
        set(d.el, 'cx', x);
        set(d.el, 'cy', y);
      }
    };
  },
  /** Matrix and glyph: a grid of dots draws the ellipse; a wave of light goes round it. */
  matrix(svg, small) {
    const n = small ? 5 : 9;
    const cell = 1.9 / (n - 1);
    const dots: { el: SVGCircleElement; ring: number; core: number; ang: number }[] = [];
    for (let row = 0; row < n; row++) {
      for (let col = 0; col < n; col++) {
        const gx = (col / (n - 1)) * 2 - 1;
        const gy = (row / (n - 1)) * 2 - 1;
        const x = gx * COS + gy * SIN;
        const y = -gx * SIN + gy * COS;
        const e = Math.hypot(x / 0.95, y / (0.95 * FLAT));
        const ring = Math.exp(-(((e - 0.78) / (small ? 0.3 : 0.2)) ** 2));
        const core = Math.exp(-((e / (small ? 0.3 : 0.22)) ** 2));
        if (ring < 0.02 && core < 0.02 && small) continue;
        dots.push({ el: svgEl('circle', { cx: (gx * 0.95).toFixed(3), cy: (gy * 0.95).toFixed(3), fill: 'currentColor' }, svg), ring, core, ang: Math.atan2(y / FLAT, x) });
      }
    }
    const period = PERIOD.matrix;
    return (t) => {
      const head = ((t / period) % 1) * TAU;
      const pulse = 0.5 + 0.5 * Math.cos(2 * head);
      for (const d of dots) {
        const wave = (0.5 + 0.5 * Math.cos(head - d.ang)) ** 3;
        const lit = Math.max(d.ring * (0.25 + 0.75 * wave), d.core * (0.45 + 0.4 * pulse));
        set(d.el, 'r', cell * (small ? 0.2 + 0.32 * lit : 0.14 + 0.3 * lit));
        set(d.el, 'opacity', (small ? 0.22 : 0.12) + (small ? 0.78 : 0.88) * lit);
      }
    };
  },
  /** Pixel drift: the dots leave a grid, form the orbit, turn once and settle back. */
  drift(svg, small) {
    const n = small ? 9 : 12;
    const cols = small ? 3 : 4;
    const step = small ? 0.7 : 0.5;
    const grid = Array.from({ length: n }, (_, i): [number, number] => [((i % cols) - (cols - 1) / 2) * step, (Math.floor(i / cols) - 1) * step]);
    // Each grid dot takes the orbit slot in the same direction, so the paths hardly cross.
    const slot: number[] = [];
    grid
      .map((g, i) => [Math.atan2(g[1], g[0]), i] as const)
      .sort((a, b) => a[0] - b[0])
      .forEach(([, i], k) => {
        slot[i] = (k / n) * TAU;
      });
    const dots = grid.map(([gx, gy], i) => ({ gx, gy, slot: slot[i] ?? 0, el: svgEl('circle', { fill: 'currentColor', r: small ? 0.21 : 0.085 }, svg) }));
    const period = PERIOD.drift;
    return (t) => {
      const p = (t / period) % 1;
      const out = clamp((p - 0.08) / 0.27);
      const spin = ease(clamp((p - 0.38) / 0.3));
      const back = clamp((p - 0.72) / 0.24);
      dots.forEach((d, i) => {
        const stagger = i * 0.012;
        const m = ease(clamp(out - stagger)) * (1 - ease(clamp(back - stagger)));
        // Small: a rounder orbit, so nine dots stay apart at 16 px.
        const [ex, ey] = small ? onEllipse(d.slot + spin * TAU, 0.95, 0.62) : onEllipse(d.slot + spin * TAU, 0.9);
        set(d.el, 'cx', d.gx + (ex - d.gx) * m);
        set(d.el, 'cy', d.gy + (ey - d.gy) * m);
        set(d.el, 'opacity', (small ? 0.6 : 0.45) + (small ? 0.4 : 0.55) * m);
      });
    };
  },
  /** The novo3d mark in one colour: a ring, a dashed orbit and two opposite dots, in step. */
  sigma(svg, small) {
    const dash = small ? null : svgEl('path', { d: ellipsePath(0.92), fill: 'none', stroke: 'currentColor', 'stroke-width': 0.05, 'stroke-dasharray': '0.08 0.14', 'stroke-linecap': 'round', opacity: 0.4 }, svg);
    const rc = small ? 0.5 : 0.42;
    const core = svgEl('path', { d: ellipsePath(rc), fill: 'currentColor', opacity: 0.18 }, svg);
    svgEl('path', { d: ellipsePath(rc), fill: 'none', stroke: 'currentColor', 'stroke-width': small ? 0.16 : 0.13 }, svg);
    const a = svgEl('circle', { fill: 'currentColor', r: small ? 0.16 : 0.1 }, svg);
    const b = svgEl('circle', { fill: 'currentColor', r: small ? 0.16 : 0.1 }, svg);
    const r = small ? 1 : 0.92;
    const flat = small ? 0.62 : FLAT;
    const period = PERIOD.sigma;
    return (t) => {
      const p = (t / period) % 1;
      const turn = p * TAU;
      const [ax, ay] = onEllipse(turn + Math.PI, r, flat);
      const [bx, by] = onEllipse(turn, r, flat);
      set(a, 'cx', ax);
      set(a, 'cy', ay);
      set(b, 'cx', bx);
      set(b, 'cy', by);
      if (dash) set(dash, 'stroke-dashoffset', -p * 4.4);
      set(core, 'opacity', 0.14 + 0.3 * Math.abs(Math.cos(turn)) ** 4);
    };
  },
};

/*
 * The shared clock. One requestAnimationFrame for every SVG loader on the page. It runs only
 * while the window is visible, the Animations level is full and at least one loader is on screen
 * (an IntersectionObserver keeps `seen`); a loader taken out of the page leaves the set at the
 * next frame. Reduced and off draw each loader's still frame once and run nothing.
 */
type Live = { el: HTMLElement; loop: Loop; rest: number; seen: boolean; age: number };

const live = new Set<Live>();
const byEl = new WeakMap<Element, Live>();
let raf = 0;
let watching = false;
let sight: IntersectionObserver | null = null;

/** Whether the loops run at an Animations level (`:root[data-motion]`): not when reduced or off. */
export function isMoving(level: string | undefined): boolean {
  return level !== 'reduced' && level !== 'off';
}

function moving(): boolean {
  return isMoving(document.documentElement.dataset.motion);
}

function animate(el: HTMLElement, loop: Loop) {
  const kind = el.className.match(/ld-(\w+)/)?.[1] as SvgLoaderKind;
  const entry: Live = { el, loop, rest: REST[kind] ?? 0, seen: true, age: 0 };
  loop(entry.rest);
  if (typeof requestAnimationFrame === 'undefined') return;
  live.add(entry);
  byEl.set(el, entry);
  watch();
  sight?.observe(el);
  run();
}

function run() {
  if (!raf && live.size && moving() && !document.hidden) raf = requestAnimationFrame(frame);
}

function frame(now: number) {
  raf = 0;
  if (document.hidden || !moving()) return;
  const t = now / 1000;
  let drawn = false;
  for (const entry of live) {
    if (!entry.el.isConnected) {
      // Built but not yet placed: give it a second before it counts as gone.
      if (entry.age++ < 60) continue;
      live.delete(entry);
      sight?.unobserve(entry.el);
      continue;
    }
    entry.age = 61;
    if (!entry.seen) continue;
    entry.loop(t);
    drawn = true;
  }
  // Something is on screen, or may be soon: keep the clock. Nothing is: stop until one shows.
  if (drawn || [...live].some((e) => e.age <= 60)) run();
}

function watch() {
  if (watching) return;
  watching = true;
  if (typeof IntersectionObserver !== 'undefined') {
    sight = new IntersectionObserver((records) => {
      for (const r of records) {
        const entry = byEl.get(r.target);
        if (entry) entry.seen = r.isIntersecting;
      }
      run();
    });
  }
  document.addEventListener('visibilitychange', run);
  // The Animations level changes: still every loader, or start the clock again.
  new MutationObserver(() => {
    if (moving()) return run();
    for (const entry of live) entry.loop(entry.rest);
  }).observe(document.documentElement, { attributes: true, attributeFilter: ['data-motion'] });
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
