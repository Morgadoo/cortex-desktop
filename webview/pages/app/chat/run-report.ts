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

/** A call the person stopped (`cancelled_outcome` in turn/engine.rs): it did not finish, and nothing in it failed. */
export function wasStopped(part: { isError?: boolean; output: string | null }): boolean {
  return part.isError === true && /^Cancelled by the user\.$/.test(part.output ?? '');
}
