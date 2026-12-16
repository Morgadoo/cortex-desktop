/**
 * Colour contrast as WCAG 2 measures it: parse a CSS colour (hex, `rgb()`/`rgba()`, `oklch()`),
 * lay a translucent one over the surface under it, and take the ratio of their luminances.
 *
 * Pure, so the tests can hold every text and surface token pair to AA (4.5:1 for text, 3:1 for
 * controls and focus rings) in both themes and every palette, and the appearance code can pick
 * readable text for any accent the user chooses.
 */

/** Red, green, blue in 0..1 (sRGB, gamma-encoded) and alpha in 0..1. */
export type Rgba = [number, number, number, number];

/** WCAG AA: body text, and large text or the parts of a control one must see. */
export const AA_TEXT = 4.5;
export const AA_UI = 3;

const clamp = (v: number) => Math.min(1, Math.max(0, v));

/** A CSS colour as RGBA, or null when it is not one this parser knows (a gradient, `var()`). */
export function parseColor(css: string): Rgba | null {
  const s = css.trim().toLowerCase();
  const hex = s.match(/^#([0-9a-f]{3,8})$/);
  if (hex) {
    let h = hex[1]!;
    if (h.length === 3 || h.length === 4) h = [...h].map((c) => c + c).join('');
    if (h.length !== 6 && h.length !== 8) return null;
    const n = (i: number) => parseInt(h.slice(i, i + 2), 16) / 255;
    return [n(0), n(2), n(4), h.length === 8 ? n(6) : 1];
  }
  const fn = s.match(/^(rgba?|oklch)\((.*)\)$/);
  if (!fn) return null;
  // Both syntaxes: `rgba(1, 2, 3, 0.5)` and `rgb(1 2 3 / 50%)`.
  const parts = fn[2]!
    .replace(/\s*\/\s*/, ' / ')
    .split(/[\s,]+/)
    .filter(Boolean);
  const slash = parts.indexOf('/');
  const alphaPart = slash >= 0 ? parts[slash + 1] : fn[1] === 'rgba' ? parts[3] : undefined;
  const values = (slash >= 0 ? parts.slice(0, slash) : parts).slice(0, 3);
  if (values.length !== 3) return null;
  const num = (p: string, scale: number) => (p.endsWith('%') ? (parseFloat(p) / 100) * scale : parseFloat(p));
  const alpha = alphaPart === undefined ? 1 : clamp(num(alphaPart, 1));
  if (fn[1] === 'oklch') {
    const [l, c, h] = [num(values[0]!, 1), num(values[1]!, 0.4), parseFloat(values[2]!)];
    return [...oklchToSrgb(l, c, h), alpha] as Rgba;
  }
  const [r, g, b] = values.map((p) => clamp(num(p, 255) / 255));
  return [r!, g!, b!, alpha];
}

/** OKLCH to gamma-encoded sRGB, clipped to the gamut (as a browser shows it). */
function oklchToSrgb(l: number, c: number, hDeg: number): [number, number, number] {
  const h = (hDeg * Math.PI) / 180;
  const a = c * Math.cos(h);
  const b = c * Math.sin(h);
  const l_ = (l + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m_ = (l - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s_ = (l - 0.0894841775 * a - 1.291485548 * b) ** 3;
  const linear = [4.0767416621 * l_ - 3.3077115913 * m_ + 0.2309699292 * s_, -1.2684380046 * l_ + 2.6097574011 * m_ - 0.3413193965 * s_, -0.0041960863 * l_ - 0.7034186147 * m_ + 1.707614701 * s_];
  return linear.map((v) => {
    const x = clamp(v);
    return x <= 0.0031308 ? 12.92 * x : 1.055 * x ** (1 / 2.4) - 0.055;
  }) as [number, number, number];
}

/** `top` laid over an opaque `base`: what the eye sees of a translucent hover or tint. */
export function over(top: Rgba, base: Rgba): Rgba {
  const a = top[3];
  return [top[0] * a + base[0] * (1 - a), top[1] * a + base[1] * (1 - a), top[2] * a + base[2] * (1 - a), 1];
}

/** WCAG relative luminance of an opaque colour. */
export function luminance(c: Rgba): number {
  const lin = (v: number) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
  return 0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2]);
}

/** The contrast ratio, 1 to 21, of `fg` on the opaque `bg` (a translucent `fg` is laid over it). */
export function contrast(fg: Rgba, bg: Rgba): number {
  const a = luminance(over(fg, bg));
  const b = luminance(bg);
  return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
}

/** Of near-black and white, the text colour that reads best on `fill` (any CSS colour). */
export function readableOn(fill: string, dark = '#111111', light = '#ffffff'): string {
  const c = parseColor(fill);
  if (!c) return light;
  const solid = over(c, [1, 1, 1, 1]);
  return contrast(parseColor(dark)!, solid) >= contrast(parseColor(light)!, solid) ? dark : light;
}
