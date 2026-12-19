/**
 * The streaming-render measurement (docs/performance.md). Off unless `cortex.perf` is `1` in this
 * computer's local storage when the page starts; then it times each frame's re-render, counts
 * sidebar and main-view renders, Markdown conversions and translated nodes, and offers
 * `window.cortexPerf.replay()`, which streams a synthetic answer through the same handler a real
 * one goes through. No model, no backend turn and no network: the fake chat lives only in the page.
 *
 * Off, the hooks below are a boolean check each and `window.cortexPerf` does not exist.
 */
import { logInfo } from '../../../shared/logger';
import type { ChatEvent } from './api';
import { chunks, perfCorpus } from './perf-corpus';
import { textPref } from './prefs';

/** Set to `1` (then reload) to switch the measurement on for this computer. */
const FLAG = textPref('cortex.perf');

/** Read once: a page that starts without the flag never measures. */
export const perfOn = FLAG.get() === '1';

/** What the hooks count while a replay records. */
export type Counter = 'sidebar' | 'main' | 'markdown' | 'markdown-chars' | 'translated';

const counts = new Map<Counter, number>();
const frames: number[] = [];
/** Per frame, how long the oldest received text not yet shown had waited (chat/stream-text.ts). */
const lags: number[] = [];
let recording = false;

/** How far the shown text is behind the received text, once per streaming frame. */
export function perfLag(ms: number) {
  if (recording) lags.push(ms);
}

/** Adds to a counter while a replay records. */
export function perfCount(counter: Counter, by = 1) {
  if (recording) counts.set(counter, (counts.get(counter) ?? 0) + by);
}

/** Runs one frame's re-render, timing it while a replay records. */
export function perfFrame(render: () => void) {
  if (!recording) return render();
  const start = performance.now();
  render();
  frames.push(performance.now() - start);
}

export interface Spread {
  p50: number;
  p95: number;
  max: number;
}

/** Nearest-rank percentile (`p` from 0 to 1); 0 for no values. */
export function percentile(values: readonly number[], p: number): number {
  if (!values.length) return 0;
  const sorted = [...values].sort((a, b) => a - b);
  const rank = Math.min(sorted.length, Math.max(1, Math.ceil(p * sorted.length)));
  return sorted[rank - 1]!;
}

export function spread(values: readonly number[]): Spread {
  return { p50: percentile(values, 0.5), p95: percentile(values, 0.95), max: percentile(values, 1) };
}

/**
 * The p95 of the first and last quarter of the frames, in order, and their ratio: above 1 the
 * frames get slower as the answer grows, which is what re-rendering all of it every frame does.
 */
export function quarterGrowth(values: readonly number[]): { first: number; last: number; ratio: number } {
  const quarter = Math.max(1, Math.floor(values.length / 4));
  const first = percentile(values.slice(0, quarter), 0.95);
  const last = percentile(values.slice(-quarter), 0.95);
  return { first, last, ratio: first > 0 ? last / first : 0 };
}

const round = (n: number) => Math.round(n * 100) / 100;
const rounded = ({ p50, p95, max }: Spread): Spread => ({ p50: round(p50), p95: round(p95), max: round(max) });

export interface PerfReport {
  chars: number;
  chunk: number;
  events: number;
  /** Frames in which the page re-rendered. */
  frames: number;
  /** Time in the re-render of each frame (the listeners of `changed()`), ms. */
  frameMs: Spread;
  firstQuarterP95: number;
  lastQuarterP95: number;
  growth: number;
  /** Time between the replay's frames, ms: the re-render plus style, layout and paint. */
  intervalMs: Spread;
  /** Time between consecutive animation frames over the whole replay, ms (16.7 at 60 Hz). */
  frameGapMs: Spread;
  /** How long received text waited before it was shown (the reveal pacer), ms. */
  lagMs: Spread;
  /** The replay's pace: `chunk` characters a frame, or `tps` tokens a second, maybe in bursts. */
  pace: string;
  sidebarRenders: number;
  mainRenders: number;
  /** Markdown conversions, and the characters they parsed in all. */
  markdownParses: number;
  markdownChars: number;
  translatedPerFrame: number;
  totalMs: number;
}

/** What the replay needs from the shell, which owns the views and the event handler. */
export interface ReplayHost {
  /** The handler every `chat://event` goes through. */
  feed(event: ChatEvent): void;
  /** Shows the chat `id`; the function returned drops its live turn and goes back. */
  open(id: string): () => void;
  /**
   * Lists chats `ids` in the sidebar as if they existed, for chats that run beside the open one;
   * the function returned drops them and their live turns.
   */
  background(ids: string[]): () => void;
}

const nextFrame = () => new Promise<number>((resolve) => requestAnimationFrame(resolve));

/** How a replay sends its text: by frame (the default), at `tps` tokens a second, or in bursts. */
export interface ReplayOptions {
  chars?: number;
  /** Characters per piece when sending one piece a frame. */
  chunk?: number;
  /** Tokens a second (about four characters each), sent on a clock instead of one a frame. */
  tps?: number;
  /** With `tps`: the same rate as a cloud provider sends it, 100 characters every so often. */
  bursty?: boolean;
  /**
   * Chats answering at the same time, listed in the sidebar with their running mark, each sent a
   * piece every frame: the cost of the activity indicators that several parallel tasks show.
   */
  parallel?: number;
}

/** When each piece is sent, ms from the start; null for one piece a frame. */
function schedule(options: ReplayOptions, pieces: number): number[] | null {
  if (!options.tps) return null;
  const every = 1000 / options.tps;
  return Array.from({ length: pieces }, (_, i) => i * every);
}

async function replay(host: ReplayHost, options: ReplayOptions = {}): Promise<PerfReport> {
  const chars = options.chars ?? 20_000;
  // On a clock: four characters a token, or a hundred a burst at the same rate.
  const chunk = options.tps ? (options.bursty ? 100 : 4) : (options.chunk ?? 20);
  const pieces = chunks(perfCorpus(chars), chunk);
  const times = schedule({ ...options, tps: options.tps && options.bursty ? options.tps / 25 : options.tps }, pieces.length);
  const id = `perf-replay-${Date.now()}`;
  const beside = Array.from({ length: options.parallel ?? 0 }, (_, i) => `${id}-beside-${i}`);
  // The open chat is listed too: a chat the page does not know makes its start reload the list,
  // which would drop the others.
  const dropBeside = beside.length ? host.background([id, ...beside]) : () => {};
  const back = host.open(id);
  for (const other of beside) host.feed({ type: 'started', conversationId: other });
  // Let the chat view build and its (failed) load of the unknown id settle before measuring.
  for (let i = 0; i < 10; i++) await nextFrame();
  counts.clear();
  frames.length = 0;
  lags.length = 0;
  const intervals: number[] = [];
  const gaps: number[] = [];
  recording = true;
  const started = performance.now();
  // Every animation frame of the replay, whoever asked for it, to see the frames the page drops.
  let watching = true;
  let lastFrame = -1;
  const watch = (t: number) => {
    if (lastFrame >= 0) gaps.push(t - lastFrame);
    lastFrame = t;
    if (watching) requestAnimationFrame(watch);
  };
  requestAnimationFrame(watch);
  try {
    host.feed({ type: 'started', conversationId: id });
    let previous = await nextFrame();
    const begin = previous;
    for (let i = 0; i < pieces.length; ) {
      // One piece a frame, or every piece whose time has come.
      let due = times ? 0 : 1;
      while (times && i + due < pieces.length && times[i + due]! <= previous - begin) due++;
      for (const text of pieces.slice(i, i + due)) host.feed({ type: 'text', conversationId: id, text });
      for (const other of beside) host.feed({ type: 'text', conversationId: other, text: pieces[i % pieces.length]! });
      i += due;
      const now = await nextFrame();
      intervals.push(now - previous);
      previous = now;
    }
    // The pacer's last words. No `done`: the handler would read the chat back from disk.
    for (let i = 0; i < 30; i++) await nextFrame();
  } finally {
    watching = false;
    recording = false;
    dropBeside();
    back();
  }
  const frame = spread(frames);
  const growth = quarterGrowth(frames);
  const count = (c: Counter) => counts.get(c) ?? 0;
  const report: PerfReport = {
    chars,
    chunk,
    events: pieces.length + 1,
    frames: frames.length,
    frameMs: { p50: round(frame.p50), p95: round(frame.p95), max: round(frame.max) },
    firstQuarterP95: round(growth.first),
    lastQuarterP95: round(growth.last),
    growth: round(growth.ratio),
    intervalMs: rounded(spread(intervals)),
    frameGapMs: rounded(spread(gaps)),
    lagMs: rounded(spread(lags)),
    pace: `${options.tps ? `${options.tps} tok/s${options.bursty ? ' in bursts' : ''}` : `${chunk} chars a frame`}${beside.length ? `, ${beside.length} chats beside` : ''}`,
    sidebarRenders: count('sidebar'),
    mainRenders: count('main'),
    markdownParses: count('markdown'),
    markdownChars: count('markdown-chars'),
    translatedPerFrame: round(count('translated') / Math.max(1, frames.length)),
    totalMs: Math.round(performance.now() - started),
  };
  last = report;
  // One row per number: a table of the nested report would show only its nested objects.
  console.table(Object.fromEntries(Object.entries(report).flatMap(([k, v]) => (typeof v === 'object' ? Object.entries(v).map(([s, n]) => [`${k}.${s}`, n]) : [[k, v]]))));
  // Also in the app's log file, where a run started without the developer tools can be read.
  logInfo(`[Cortex perf] ${JSON.stringify(report)}`);
  return report;
}

let last: PerfReport | null = null;

declare global {
  interface Window {
    /** Only when the `cortex.perf` flag was on at startup (docs/performance.md). */
    cortexPerf?: {
      replay(options?: ReplayOptions): Promise<PerfReport>;
      last(): PerfReport | null;
    };
  }
}

/** Offers `window.cortexPerf`, when the flag is on. */
export function installPerf(host: ReplayHost) {
  if (!perfOn) return;
  let running = false;
  window.cortexPerf = {
    replay: async (options) => {
      if (running) throw new Error('A replay is already running.');
      running = true;
      try {
        return await replay(host, options);
      } finally {
        running = false;
      }
    },
    last: () => last,
  };
}
