/**
 * The chart widget: bars, a line or a pie from a small table, drawn as SVG with the app's colours
 * (not Chart.js: a few dozen shapes need no library, and SVG follows the theme through CSS). The
 * geometry is plain functions the tests check; `renderChart` only builds the elements. Each mark
 * has its value as a tooltip, and the numbers are also in the widget's text for screen readers.
 */
import { h } from '../../ui/h';
import { type Chart, formatNumber, withUnit } from './spec';

const SVG = 'http://www.w3.org/2000/svg';
/** The drawing's own units; it scales to the answer's width. */
export const VIEW = { width: 560, height: 200, left: 44, right: 8, top: 10, bottom: 24 };
/** Distinct series colours (CSS classes s0…s5); more series reuse them. */
const COLOURS = 6;

export interface Axis {
  min: number;
  max: number;
  ticks: number[];
}

/** A value axis that starts at zero (or below it) and ends on a round number. */
export function niceAxis(values: number[], count = 4): Axis {
  const lo = Math.min(0, ...values);
  const hi = Math.max(0, ...values);
  const range = hi - lo || 1;
  const rough = range / count;
  const magnitude = 10 ** Math.floor(Math.log10(rough));
  const norm = rough / magnitude;
  const step = (norm <= 1 ? 1 : norm <= 2 ? 2 : norm <= 2.5 ? 2.5 : norm <= 5 ? 5 : 10) * magnitude;
  const min = Math.floor(lo / step) * step;
  const max = Math.ceil(hi / step) * step || step;
  const ticks: number[] = [];
  for (let t = min; t <= max + step / 2; t += step) ticks.push(Math.round(t / step) * step);
  return { min, max, ticks };
}

export interface Bar {
  series: number;
  label: number;
  x: number;
  y: number;
  width: number;
  height: number;
  value: number;
}

const plotWidth = () => VIEW.width - VIEW.left - VIEW.right;
const plotHeight = () => VIEW.height - VIEW.top - VIEW.bottom;

/** Where a value sits on the drawing's vertical axis. */
export function yOf(value: number, axis: Axis): number {
  return VIEW.top + plotHeight() * (1 - (value - axis.min) / (axis.max - axis.min));
}

/** The centre of label `i`'s slot. */
export function xOf(i: number, count: number): number {
  return VIEW.left + (plotWidth() / count) * (i + 0.5);
}

/** Grouped bars: each label a group, each series a bar in it, from the zero line. */
export function barLayout(c: Chart, axis: Axis): Bar[] {
  const group = plotWidth() / c.labels.length;
  const inner = group * 0.72;
  const width = inner / c.series.length;
  const zero = yOf(0, axis);
  return c.series.flatMap((s, si) =>
    s.values.map((value, li) => {
      const y = yOf(value, axis);
      return { series: si, label: li, x: VIEW.left + group * li + (group - inner) / 2 + width * si, y: Math.min(y, zero), width: Math.max(1, width - 2), height: Math.max(1, Math.abs(zero - y)), value };
    })
  );
}

/** Which labels the horizontal axis writes: all up to 12, then every n-th. */
export function shownLabels(count: number): number[] {
  const every = Math.ceil(count / 12);
  return [...Array(count).keys()].filter((i) => i % every === 0);
}

export interface Slice {
  label: number;
  value: number;
  share: number;
  path: string;
}

/** A ring's slices, clockwise from the top. */
export function pieLayout(values: number[], cx = 90, cy = 90, outer = 80, inner = 50): Slice[] {
  const total = values.reduce((a, b) => a + b, 0) || 1;
  let start = -Math.PI / 2;
  return values.map((value, label) => {
    const share = value / total;
    // A whole ring cannot be one arc: stop just short of the full turn.
    const sweep = Math.min(share * Math.PI * 2, Math.PI * 2 - 1e-4);
    const end = start + sweep;
    const large = sweep > Math.PI ? 1 : 0;
    const p = (r: number, a: number) => `${(cx + r * Math.cos(a)).toFixed(2)} ${(cy + r * Math.sin(a)).toFixed(2)}`;
    const path = value > 0 ? `M ${p(outer, start)} A ${outer} ${outer} 0 ${large} 1 ${p(outer, end)} L ${p(inner, end)} A ${inner} ${inner} 0 ${large} 0 ${p(inner, start)} Z` : '';
    start = end;
    return { label, value, share, path };
  });
}

function svg<K extends keyof SVGElementTagNameMap>(tag: K, attrs: Record<string, string | number>, ...children: (Node | string)[]): SVGElementTagNameMap[K] {
  const el = document.createElementNS(SVG, tag);
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, String(v));
  el.append(...children);
  return el;
}

const tip = (text: string) => svg('title', {}, text);

/** The chart's body: the drawing and, for several series or a pie, its legend. */
export function renderChart(c: Chart): Node[] {
  const value = (v: number) => withUnit(v, c.unit);
  if (c.type === 'pie') {
    const slices = pieLayout(c.series[0]!.values);
    const ring = svg('svg', { viewBox: '0 0 180 180', class: 'w-pie', 'aria-hidden': 'true' });
    for (const s of slices) if (s.path) ring.append(svg('path', { d: s.path, class: `w-mark s${s.label % COLOURS}` }, tip(`${c.labels[s.label]}: ${value(s.value)}`)));
    const legend = h(
      'ul',
      { class: 'w-legend w-legend-pie' },
      slices.map((s) =>
        h('li', {}, h('i', { class: `w-key s${s.label % COLOURS}` }), h('span', { class: 'w-key-label' }, c.labels[s.label]!), h('span', { class: 'w-key-value' }, `${value(s.value)} · ${formatNumber(Math.round(s.share * 1000) / 10)} %`))
      )
    );
    return [h('div', { class: 'w-pie-row no-translate' }, ring, legend)];
  }
  const axis = niceAxis(c.series.flatMap((s) => s.values));
  const drawing = svg('svg', { viewBox: `0 0 ${VIEW.width} ${VIEW.height}`, class: `w-chart w-chart-${c.type}`, 'aria-hidden': 'true' });
  for (const t of axis.ticks) {
    const y = yOf(t, axis).toFixed(1);
    drawing.append(
      svg('line', { x1: VIEW.left, x2: VIEW.width - VIEW.right, y1: y, y2: y, class: t === 0 ? 'w-zero' : 'w-grid' }),
      svg('text', { x: VIEW.left - 6, y: Number(y) + 4, class: 'w-axis', 'text-anchor': 'end' }, formatNumber(t))
    );
  }
  for (const i of shownLabels(c.labels.length)) drawing.append(svg('text', { x: xOf(i, c.labels.length).toFixed(1), y: VIEW.height - 6, class: 'w-axis', 'text-anchor': 'middle' }, c.labels[i]!));
  if (c.type === 'bar') {
    for (const b of barLayout(c, axis)) {
      const name = c.series.length > 1 && c.series[b.series]!.name ? `${c.series[b.series]!.name}, ` : '';
      const rect = svg('rect', { x: b.x.toFixed(1), y: b.y.toFixed(1), width: b.width.toFixed(1), height: b.height.toFixed(1), rx: 3, class: `w-mark w-bar s${b.series % COLOURS}` }, tip(`${name}${c.labels[b.label]}: ${value(b.value)}`));
      rect.style.setProperty('--w-i', String(b.label));
      drawing.append(rect);
    }
  } else {
    c.series.forEach((s, si) => {
      const points = s.values.map((v, i) => `${xOf(i, c.labels.length).toFixed(1)},${yOf(v, axis).toFixed(1)}`);
      drawing.append(svg('polyline', { points: points.join(' '), class: `w-line-path s${si % COLOURS}`, pathLength: 1 }));
      s.values.forEach((v, i) =>
        drawing.append(svg('circle', { cx: xOf(i, c.labels.length).toFixed(1), cy: yOf(v, axis).toFixed(1), r: 3.5, class: `w-mark w-dot s${si % COLOURS}` }, tip(`${s.name ? `${s.name}, ` : ''}${c.labels[i]}: ${value(v)}`)))
      );
    });
  }
  const named = c.series.filter((s) => s.name);
  const legend =
    c.series.length > 1 && named.length
      ? h(
          'ul',
          { class: 'w-legend' },
          c.series.map((s, i) => h('li', {}, h('i', { class: `w-key s${i % COLOURS}` }), h('span', {}, s.name)))
        )
      : null;
  return [h('div', { class: 'w-chart-box no-translate' }, drawing, legend)];
}
