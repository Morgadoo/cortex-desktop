/**
 * How much glass the glass material has (openspec glass-materials): three materials, Transparente,
 * Normal and Fosco (Glassloom's Clear, Regular and Frosted), an intensity, a "less transparency"
 * switch, and a floor under every tint so text on glass keeps WCAG AA over whatever is behind it.
 *
 * The numbers are worked out here and written to `<html>` as plain variables (`--glass-alpha-*`,
 * `--glass-blur-px`, `--glass-sat`, `--glass-light`); tokens.css builds the tints and the blur
 * from them, so the rules that turn glass opaque (no blur drawn, less transparency) still win.
 * Pure but for `applyGlassLevels`, so the tests can hold every material to AA.
 */

import { choice, flag, number } from '../core/prefs';
import { AA_TEXT, contrast, over, type Rgba } from './contrast';

export type GlassMaterial = 'clear' | 'regular' | 'frosted';

/** In the order the picker shows them; Normal is the look the glass had before. */
export const GLASS_MATERIALS: { id: GlassMaterial; label: string; hint: string }[] = [
  { id: 'clear', label: 'Transparent', hint: 'More of what is behind shows through, lightly blurred' },
  { id: 'regular', label: 'Normal', hint: 'Balanced: tinted and blurred' },
  { id: 'frosted', label: 'Frosted', hint: 'Strongly blurred and nearly opaque, calm over busy pictures' },
];

export const glassMaterialPref = choice<GlassMaterial>('cortex.glassMaterial', ['clear', 'regular', 'frosted'], 'regular');
/** 0 to 100; 50 is the material as designed. */
export const glassIntensityPref = number('cortex.glassIntensity', 50);
/** "Reduzir transparência": glass and the picture's panel turn opaque. The system's own request also counts. */
export const reduceTransparencyPref = flag('cortex.reduceTransparency', false);

export function storedIntensity(): number {
  const v = glassIntensityPref.get();
  return Math.min(100, Math.max(0, Math.round(v)));
}

/** The tints' opacity in percent, the blur, its saturation, and how bright the rim and light are (1 = as designed). */
export interface GlassLevels {
  /** Menus, dialogs, popovers, the sticky prompt, toasts, question cards. */
  float: number;
  /** The composer. */
  input: number;
  /** The panel under the messages over a backdrop picture. */
  panel: number;
  blur: number;
  sat: number;
  light: number;
}

/** Per material at intensity 50. Normal is exactly the look of glass.css and tokens.css before. */
const BASE: Record<GlassMaterial, { dark: GlassLevels; light: GlassLevels }> = {
  regular: {
    dark: { float: 96, input: 70, panel: 58, blur: 22, sat: 1.7, light: 1 },
    light: { float: 96, input: 66, panel: 58, blur: 22, sat: 1.6, light: 1 },
  },
  clear: {
    dark: { float: 84, input: 50, panel: 40, blur: 12, sat: 1.9, light: 1.25 },
    light: { float: 82, input: 46, panel: 40, blur: 12, sat: 1.8, light: 1.25 },
  },
  frosted: {
    dark: { float: 98, input: 86, panel: 76, blur: 36, sat: 1.2, light: 0.7 },
    light: { float: 98, input: 84, panel: 76, blur: 36, sat: 1.15, light: 0.7 },
  },
};

const clampPct = (v: number) => Math.min(100, Math.max(30, Math.round(v)));

/**
 * The levels for a material and an intensity (0 to 100). Above 50 the glass is clearer, blurs
 * more and catches more light; below, it is more opaque, blurs less and is darker at the rim.
 */
export function glassLevels(material: GlassMaterial, intensity: number, dark: boolean): GlassLevels {
  const base = BASE[material][dark ? 'dark' : 'light'];
  const t = (Math.min(100, Math.max(0, intensity)) - 50) / 50;
  return {
    float: clampPct(base.float - 12 * t),
    input: clampPct(base.input - 14 * t),
    panel: clampPct(base.panel - 14 * t),
    blur: Math.round(base.blur * (1 + 0.4 * t)),
    sat: Math.round(base.sat * 100) / 100,
    light: Math.round(base.light * (1 + 0.5 * t) * 100) / 100,
  };
}

/**
 * The least opacity, in percent, at which `fg` laid on `tint` keeps AA over every colour in
 * `behind` (the tint over each, as the eye sees it). 100 when even the tint alone fails.
 */
export function tintFloor(fg: Rgba, tint: Rgba, behind: readonly Rgba[], target = AA_TEXT): number {
  const ok = (pct: number) => behind.every((b) => contrast(fg, over([tint[0], tint[1], tint[2], pct / 100], b)) >= target);
  if (ok(0)) return 0;
  if (!ok(100)) return 100;
  let lo = 0;
  let hi = 100;
  while (hi - lo > 1) {
    const mid = (lo + hi) >> 1;
    if (ok(mid)) hi = mid;
    else lo = mid;
  }
  return hi;
}

/** What the page itself puts behind glass when no picture does: its colour, a bubble, and text blurred into it. */
export function pageBehind(bg: Rgba, bubble: Rgba, text: Rgba): Rgba[] {
  // A line of text under a 12 px blur or more covers about a third of its area.
  return [bg, over(bubble, bg), over([text[0], text[1], text[2], 0.35], bg)];
}

/** The floors the backdrop measurement adds (glass-backdrop.ts); none without a picture. */
export interface Floors {
  float: number;
  input: number;
  panel: number;
}

export const NO_FLOORS: Floors = { float: 0, input: 0, panel: 0 };

/** The levels with each tint raised to its floor. */
export function withFloors(levels: GlassLevels, floors: Floors): GlassLevels {
  return { ...levels, float: Math.max(levels.float, floors.float), input: Math.max(levels.input, floors.input), panel: Math.max(levels.panel, floors.panel) };
}

/** Whether glass is to be opaque: the setting, or the system's request where the engine reports one. */
export function transparencyReduced(setting: boolean, systemReduces: boolean): boolean {
  return setting || systemReduces;
}

export const REDUCE_TRANSPARENCY_QUERY = '(prefers-reduced-transparency: reduce)';

/** Writes the levels to `<html>`; tokens.css turns them into tints and the blur. */
export function applyGlassLevels(root: HTMLElement, levels: GlassLevels, material: GlassMaterial, reduced: boolean) {
  root.dataset.glass = material;
  root.dataset.transparency = reduced ? 'reduced' : 'normal';
  root.style.setProperty('--glass-alpha-float', `${levels.float}%`);
  root.style.setProperty('--glass-alpha-input', `${levels.input}%`);
  root.style.setProperty('--backdrop-panel-alpha', `${levels.panel}%`);
  root.style.setProperty('--glass-blur-px', `${levels.blur}px`);
  root.style.setProperty('--glass-sat', String(levels.sat));
  root.style.setProperty('--glass-light', String(levels.light));
}
