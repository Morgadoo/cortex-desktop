/** Session-only hands-free timings. No event payloads cross this boundary. */
const intervals = {
  pause: ['speechEnd', 'confirmed'],
  transcription: ['confirmed', 'final'],
  response: ['final', 'text'],
  tools: ['busy', 'idle'],
  synthesis: ['speak', 'playing'],
  total: ['speechEnd', 'playing'],
} as const;

export type Stage = keyof typeof intervals;
type Point = (typeof intervals)[Stage][number];
type Sample = Partial<Record<Stage, number>>;
const stages = Object.keys(intervals) as Stage[];

export function latencyHistory(now = () => performance.now()) {
  let samples: Sample[] = [];
  return {
    begin(silenceMs: number) {
      const history = samples;
      const confirmed = now();
      const times: Partial<Record<Point, number>> = { confirmed };
      if (silenceMs >= 0) times.speechEnd = confirmed - silenceMs;
      let closed = false;
      return {
        mark(point: Exclude<Point, 'speechEnd' | 'confirmed'>) {
          if (!closed) times[point] ??= now();
        },
        finish(ok: boolean) {
          if (closed) return;
          closed = true;
          if (!ok || history !== samples) return;
          const sample: Sample = {};
          for (const stage of stages) {
            const [start, end] = intervals[stage];
            const a = times[start];
            const b = times[end];
            if (a !== undefined && b !== undefined && b >= a && Number.isFinite(b - a)) sample[stage] = b - a;
          }
          samples.push(sample);
          if (samples.length > 100) samples.shift();
        },
      };
    },
    reset() {
      samples = [];
    },
    summary() {
      return stages.map((stage) => {
        const values = samples.flatMap((s) => s[stage] ?? []).sort((a, b) => a - b);
        const rank = (p: number) => values[Math.ceil(values.length * p) - 1];
        return { stage, count: values.length, p50: rank(0.5), p95: rank(0.95) };
      });
    },
  };
}

export const voiceLatency = latencyHistory();
