/**
 * What a code run reported, as the transcript reads it. No DOM here: the tests import it.
 *
 * In a code task `run_code` runs as the Shell's `run` in the task's sandbox, whose report has no
 * `files` (change `dogfood-fixes-1`: such a step left the transcript blank and the turn looking
 * as if it never ended), so every field the page reads gets a value.
 */
export interface RunReport {
  language: string;
  exit_code: number | null;
  timed_out: boolean;
  seconds: number;
  stdout: string;
  stderr: string;
  files: { name: string; bytes: number; new: boolean }[];
  isolated: boolean;
}

export function streams(report: Pick<RunReport, 'stdout' | 'stderr'>) {
  return (['stdout', 'stderr'] as const).filter((key) => report[key].trim());
}

export function parseRunReport(output: string | null): RunReport | null {
  if (!output) return null;
  try {
    const raw = JSON.parse(output.slice(0, output.lastIndexOf('}') + 1)) as Partial<RunReport> | null;
    if (!raw || typeof raw !== 'object') return null;
    const text = (v: unknown) => (typeof v === 'string' ? v : '');
    return {
      language: text(raw.language),
      exit_code: typeof raw.exit_code === 'number' ? raw.exit_code : null,
      timed_out: raw.timed_out === true,
      seconds: typeof raw.seconds === 'number' ? raw.seconds : 0,
      stdout: text(raw.stdout),
      stderr: text(raw.stderr),
      files: Array.isArray(raw.files) ? raw.files : [],
      isolated: raw.isolated === true,
    };
  } catch {
    return null;
  }
}

/**
 * How a run ended: a report with an exit code other than zero is a failure, although the tool worked.
 * Not 1 with nothing printed: `grep`, `test` and `git diff --quiet` say "no" like that.
 */
export function runEnd(part: { isError?: boolean }, report: (Pick<RunReport, 'exit_code' | 'timed_out'> & Partial<RunReport>) | null): 'ok' | 'nothing' | 'failed' | 'timed-out' {
  if (report?.timed_out) return 'timed-out';
  if (!part.isError && report?.exit_code === 1 && !report.stdout?.trim() && !report.stderr?.trim()) return 'nothing';
  if (part.isError || (report && report.exit_code !== 0)) return 'failed';
  return 'ok';
}

/** What is known of a call without a result, by the engine's sentence (turn/engine/stopped.rs): the badge, and in full. */
const STOPPED: readonly [said: RegExp, badge: string, note: string][] = [
  [/^Not started: the reply was stopped/, 'Not started', 'Not started. Nothing was done.'],
  [/^Stopped while it ran: it may have/, 'May have done part of it', 'Stopped before it finished. It may have done part of its work.'],
  [/^Stopped before it finished\. It only reads/, 'Not finished', 'Stopped before it finished'],
  [/^No result: Cortex closed, .* It may have done/, 'May have done part of it', 'The result was not kept. It may have done part of its work.'],
  [/^No result: Cortex closed, .* It only reads/, 'Not finished', 'The result was not kept.'],
  // Chats from before the engine told these apart.
  [/^Cancelled by the user\.$/, 'Not finished', 'Stopped before it finished'],
];

/** How a call that was stopped, or cut off by Cortex closing, reads; null for any other. Nothing in it failed. */
export function stoppedAs(part: { isError?: boolean; output: string | null }): { badge: string; note: string } | null {
  const known = part.isError === true && STOPPED.find(([said]) => said.test(part.output ?? ''));
  return known ? { badge: known[1], note: known[2] } : null;
}

export const wasStopped = (part: { isError?: boolean; output: string | null }): boolean => stoppedAs(part) !== null;
