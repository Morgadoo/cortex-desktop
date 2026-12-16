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
let recording = false;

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
}

const nextFrame = () => new Promise<number>((resolve) => requestAnimationFrame(resolve));

async function replay(host: ReplayHost, options: { chars?: number; chunk?: number } = {}): Promise<PerfReport> {
  const chars = options.chars ?? 20_000;
  const chunk = options.chunk ?? 20;
  const pieces = chunks(perfCorpus(chars), chunk);
  const id = `perf-replay-${Date.now()}`;
  const back = host.open(id);
  // Let the chat view build and its (failed) load of the unknown id settle before measuring.
  for (let i = 0; i < 10; i++) await nextFrame();
  counts.clear();
  frames.length = 0;
  const intervals: number[] = [];
  recording = true;
  const started = performance.now();
  try {
    host.feed({ type: 'started', conversationId: id });
    let previous = await nextFrame();
    for (const text of pieces) {
      host.feed({ type: 'text', conversationId: id, text });
      const now = await nextFrame();
      intervals.push(now - previous);
      previous = now;
    }
    // The last piece's frame. No `done`: the handler would read the chat back from disk.
    await nextFrame();
    await nextFrame();
  } finally {
    recording = false;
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
    intervalMs: (({ p50, p95, max }) => ({ p50: round(p50), p95: round(p95), max: round(max) }))(spread(intervals)),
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
      replay(options?: { chars?: number; chunk?: number }): Promise<PerfReport>;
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
