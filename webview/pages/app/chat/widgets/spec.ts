/**
 * Answer widgets (change `answer-widgets-core`): what a `show` call asks for, read again on this
 * side, and the widget as text. The backend checked the call before it ran
 * (`src-tauri/src/chat/toolkit/widgets.rs`); this reads it defensively, because a chat saved by
 * another build can carry anything, and a widget that cannot be read shows a readable error
 * instead of a broken drawing.
 *
 * No DOM here: the tests import it.
 */
import type { Part } from '../../core/api';
import { plural } from '../../core/plural';
import { formatNumber as written, formatWhen } from '../../core/locale';

type ToolPart = Extract<Part, { kind: 'tool' }>;

/** The tool's name, as `tool_names::SHOW`. */
export const SHOW = 'show';

export type ChartType = 'bar' | 'line' | 'pie';
export interface Series {
  name: string;
  values: number[];
}
export interface Chart {
  kind: 'chart';
  type: ChartType;
  title?: string;
  labels: string[];
  series: Series[];
  unit?: string;
}
export interface Timer {
  kind: 'timer';
  seconds: number;
  label?: string;
}
export interface Clock {
  kind: 'clock';
  zones: string[];
}
export interface Countdown {
  kind: 'countdown';
  to: string;
  label?: string;
}
export interface Figure {
  label: string;
  value: number;
  unit?: string;
  delta?: number;
}
export interface Stat {
  kind: 'stat';
  title?: string;
  items: Figure[];
}
export type Widget = Chart | Timer | Clock | Countdown | Stat;
export type WidgetKind = Widget['kind'];

/** Read, or why not: the person sees the reason under the widget's frame. */
export type Read = { ok: true; widget: Widget } | { ok: false; kind: string; reason: string };

type Obj = Record<string, unknown>;
const isObj = (v: unknown): v is Obj => typeof v === 'object' && v !== null && !Array.isArray(v);
const text = (v: unknown, max: number): string | undefined => (typeof v === 'string' && v.trim() ? v.trim().slice(0, max) : undefined);
const num = (v: unknown): number | null => (typeof v === 'number' && Number.isFinite(v) ? v : null);

/** The parameters of a call, as the backend reads them: in `params`, as a JSON string there, or beside `kind`. */
function paramsOf(args: Obj): Obj {
  const raw = args.params;
  if (typeof raw === 'string') {
    try {
      const parsed: unknown = JSON.parse(raw);
      return isObj(parsed) ? parsed : {};
    } catch {
      return {};
    }
  }
  if (isObj(raw)) return raw;
  const { kind: _kind, ...rest } = args;
  return rest;
}

/** A `show` call's arguments as a widget, or the reason they cannot be drawn. */
export function readWidget(args: unknown): Read {
  const a = isObj(args) ? args : {};
  const kind = typeof a.kind === 'string' ? a.kind : '';
  const p = paramsOf(a);
  const fail = (reason: string): Read => ({ ok: false, kind, reason });
  switch (kind) {
    case 'chart': {
      const type = p.type;
      if (type !== 'bar' && type !== 'line' && type !== 'pie') return fail('The chart type is missing.');
      const labels = Array.isArray(p.labels) ? p.labels.map((l) => String(l).slice(0, 40)) : [];
      if (!labels.length || labels.length > 60) return fail('The chart has no labels.');
      const series: Series[] = [];
      for (const s of Array.isArray(p.series) ? p.series.slice(0, 12) : []) {
        if (!isObj(s) || !Array.isArray(s.values)) return fail('A series has no values.');
        const values = s.values.map(num);
        if (values.length !== labels.length || values.some((v) => v === null)) return fail('The values do not match the labels.');
        series.push({ name: text(s.name, 60) ?? '', values: values as number[] });
      }
      if (!series.length) return fail('The chart has no values.');
      if (type === 'pie' && (series.length !== 1 || series[0]!.values.some((v) => v < 0) || series[0]!.values.every((v) => v === 0))) return fail('A pie chart needs one series of positive values.');
      return { ok: true, widget: { kind, type, title: text(p.title, 120), labels, series, unit: text(p.unit, 12) } };
    }
    case 'timer': {
      const seconds = num(p.seconds);
      if (seconds === null || seconds < 1 || seconds > 86_400) return fail('The timer has no length.');
      return { ok: true, widget: { kind, seconds: Math.round(seconds), label: text(p.label, 60) } };
    }
    case 'clock': {
      const zones = (Array.isArray(p.zones) ? p.zones : []).filter((z): z is string => typeof z === 'string' && validZone(z)).slice(0, 6);
      return { ok: true, widget: { kind, zones } };
    }
    case 'countdown': {
      const to = text(p.to, 40);
      if (!to || countdownTarget(to) === null) return fail('The countdown has no date.');
      return { ok: true, widget: { kind, to, label: text(p.label, 60) } };
    }
    case 'stat': {
      const items: Figure[] = [];
      for (const f of Array.isArray(p.items) ? p.items.slice(0, 6) : []) {
        const label = isObj(f) ? text(f.label, 60) : undefined;
        const value = isObj(f) ? num(f.value) : null;
        if (!label || value === null) return fail('A figure has no label or value.');
        items.push({ label, value, unit: text((f as Obj).unit, 12), delta: num((f as Obj).delta) ?? undefined });
      }
      if (!items.length) return fail('There are no figures.');
      return { ok: true, widget: { kind, title: text(p.title, 120), items } };
    }
    default:
      return fail('This kind of widget is not available in this version of Cortex.');
  }
}

function validZone(zone: string): boolean {
  try {
    new Intl.DateTimeFormat('en', { timeZone: zone });
    return true;
  } catch {
    return false;
  }
}

/** When a countdown ends, in ms: a day or a date and time in local time, or with an offset. */
export function countdownTarget(to: string): number | null {
  const m = to.trim().match(/^(\d{4})-(\d{2})-(\d{2})(?:[T ](\d{2}):(\d{2})(?::(\d{2}))?)?(Z|[+-]\d{2}:?\d{2})?$/);
  if (!m) return null;
  const [, y, mo, d, hh = '0', mm = '0', ss = '0', zone] = m;
  if (zone) {
    const at = Date.parse(to.trim().replace(' ', 'T'));
    return Number.isNaN(at) ? null : at;
  }
  const at = new Date(Number(y), Number(mo) - 1, Number(d), Number(hh), Number(mm), Number(ss));
  return Number.isNaN(at.getTime()) || at.getMonth() !== Number(mo) - 1 ? null : at.getTime();
}

/** A number as the language writes it, at most three decimals. */
export function formatNumber(value: number, locale?: string): string {
  return written(value, 3, false, locale);
}

/** A value with its unit: "13,9 €", "42". */
export function withUnit(value: number, unit: string | undefined, locale?: string): string {
  return unit ? `${formatNumber(value, locale)} ${unit}` : formatNumber(value, locale);
}

/** A change in percent, signed: "+12 %", "−4,5 %". */
export function deltaText(delta: number, locale?: string): string {
  const sign = delta > 0 ? '+' : delta < 0 ? '−' : '';
  return `${sign}${formatNumber(Math.abs(delta), locale)} %`;
}

/** A timer's face: "4:59", "1:04:59". */
export function clockFace(ms: number): string {
  const total = Math.max(0, Math.ceil(ms / 1000));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  const two = (n: number) => String(n).padStart(2, '0');
  return h ? `${h}:${two(m)}:${two(s)}` : `${m}:${two(s)}`;
}

/** A length in words a person reads at a glance: "5 min", "1 h 30 min", "45 s". */
export function lengthText(seconds: number): string {
  const h = Math.floor(seconds / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  const s = seconds % 60;
  if (h) return m ? `${h} h ${m} min` : `${h} h`;
  if (m) return s ? `${m} min ${s} s` : `${m} min`;
  return `${s} s`;
}

/** Days, hours and minutes left (or past), for a countdown. */
export function timeLeft(target: number, now: number): { past: boolean; days: number; hours: number; minutes: number } {
  const ms = Math.abs(target - now);
  return { past: target < now, days: Math.floor(ms / 86_400_000), hours: Math.floor((ms % 86_400_000) / 3_600_000), minutes: Math.floor((ms % 3_600_000) / 60_000) };
}

/** The countdown's sentence: "3 days left", "5 hours left", "2 days ago". */
export function leftText(target: number, now: number): string {
  const { past, days, hours, minutes } = timeLeft(target, now);
  if (past) {
    if (days) return plural(days, { one: '{0} day ago', other: '{0} days ago' });
    return hours ? plural(hours, { one: '{0} hour ago', other: '{0} hours ago' }) : 'Now';
  }
  if (days) return plural(days, { one: '{0} day left', other: '{0} days left' });
  if (hours) return plural(hours, { one: '{0} hour left', other: '{0} hours left' });
  return minutes ? plural(minutes, { one: '{0} minute left', other: '{0} minutes left' }) : 'Now';
}

/** A chart's numbers as one line: "jan 10 €, fev 14 €", with each series named when there are several. */
export function chartData(c: Chart, locale?: string): string {
  return c.series
    .map((s) => {
      const pairs = c.labels.map((l, i) => `${l} ${withUnit(s.values[i]!, c.unit, locale)}`).join(', ');
      return s.name && c.series.length > 1 ? `${s.name}: ${pairs}` : pairs;
    })
    .join('; ');
}

/**
 * The widget as text, in English: what a screen reader hears, what Copy and the exported chat
 * carry. The page's translation layer turns it into the person's language, as whole sentences.
 */
export function altText(w: Widget, locale?: string, word?: string): string {
  switch (w.kind) {
    case 'chart':
      if (w.title && namesKind(w.title, 'chart', word)) return `${w.title}: ${chartData(w, locale)}`;
      return w.title ? `Chart ${w.title}: ${chartData(w, locale)}` : `Chart: ${chartData(w, locale)}`;
    case 'timer':
      if (w.label && namesKind(w.label, 'timer', word)) return `${w.label}: ${lengthText(w.seconds)}`;
      return w.label ? `Timer ${w.label}: ${lengthText(w.seconds)}` : `Timer: ${lengthText(w.seconds)}`;
    case 'clock':
      return w.zones.length ? `Clock: ${w.zones.map(zoneName).join(', ')}` : 'Clock: local time';
    case 'countdown': {
      const when = formatWhen(countdownTarget(w.to) ?? 0, { dateStyle: 'long', ...(w.to.length > 10 ? { timeStyle: 'short' } : {}) }, locale);
      if (w.label && namesKind(w.label, 'countdown', word)) return `${w.label}: ${when}`;
      return w.label ? `Countdown ${w.label}: ${when}` : `Countdown to ${when}`;
    }
    case 'stat': {
      const items = w.items.map((f) => `${f.label} ${withUnit(f.value, f.unit, locale)}${f.delta === undefined ? '' : ` (${deltaText(f.delta, locale)})`}`).join('; ');
      return w.title ? `${w.title}: ${items}` : items;
    }
  }
}

/** Each kind's name, the heading a widget gets when the model gave none. */
export const KIND_NAME: Record<Widget['kind'], string> = { chart: 'Chart', timer: 'Timer', clock: 'Clock', countdown: 'Countdown', stat: 'Key figures' };

/**
 * Whether the model's own heading already says what the widget is ("Timer for tea", or
 * "Temporizador de 5 minutos" when `word`, the kind's name in the interface's language, is
 * "Temporizador"), so the text alternative does not say it twice.
 */
export function namesKind(heading: string, kind: Widget['kind'], word?: string): boolean {
  const said = heading.toLocaleLowerCase();
  return [KIND_NAME[kind], word].some((name) => name !== undefined && said.includes(name.toLocaleLowerCase()));
}

/** A time zone as people say it: "Asia/Tokyo" is "Tokyo". */
export function zoneName(zone: string): string {
  return (zone.split('/').pop() ?? zone).replace(/_/g, ' ');
}

/** The widget's heading when the model gave none. */
export function defaultTitle(w: Widget): string {
  switch (w.kind) {
    case 'chart':
      return w.title ?? KIND_NAME.chart;
    case 'timer':
      return w.label ?? KIND_NAME.timer;
    case 'clock':
      return KIND_NAME.clock;
    case 'countdown':
      return w.label ?? KIND_NAME.countdown;
    case 'stat':
      return w.title ?? KIND_NAME.stat;
  }
}

/** The kind's icon, from the app's set. */
export const KIND_ICON: Record<WidgetKind, string> = { chart: 'chart', timer: 'timer', clock: 'clock', countdown: 'wait', stat: 'trend' };

/** Whether a part is a `show` call (not a type guard: a tool part of another name stays a tool part). */
export function isShowCall(part: Part): boolean {
  return part.kind === 'tool' && part.name === SHOW;
}

/**
 * Whether a `show` call stands in the answer. A refused one does only when the model did not
 * show a widget after it: a refusal the model then corrected stays in the activity list.
 */
export function showStandsAlone(parts: Part[], index: number): boolean {
  const part = parts[index]!;
  if (part.kind !== 'tool' || part.name !== SHOW) return false;
  if (!part.isError) return true;
  return !parts.slice(index + 1).some((p) => p.kind === 'tool' && p.name === SHOW && p.output !== null && !p.isError);
}

/** The widget as text in English (the caller translates it), for Copy; null for a refused call. */
export function widgetText(part: ToolPart, word?: (english: string) => string | null): string | null {
  if (part.output === null || part.isError) return null;
  const read = readWidget(part.arguments);
  return read.ok ? altText(read.widget, undefined, word?.(KIND_NAME[read.widget.kind]) ?? undefined) : null;
}
