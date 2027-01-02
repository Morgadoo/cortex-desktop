/**
 * How a program or a command reads in the conversation (change `calm-long-runs`): one row with
 * what ran and how it ended, which opens on the code or the output, and what it printed.
 */
import type { Part } from '../core/api';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { activity } from '../ui/activity';
import { showAdvanced } from '../core/prefs';
import { parseRunReport, runEnd, streams, stoppedAs, wasStopped, type RunReport } from './run-report';
import { searchReasons } from './search-notice';
import { argumentHint } from './tool-labels';

/** The tool that runs one shell command. */
export const RUN_COMMAND = 'bash__run';

/** Whether a call failed: a command counts by what it reported, as its tool works also when the command does not. */
export function callFailed(part: Extract<Part, { kind: 'tool' }>): boolean {
  const end = runEnd(part, part.name === RUN_COMMAND ? parseRunReport(part.output) : null);
  return !wasStopped(part) && (end === 'failed' || end === 'timed-out');
}

/**
 * The runs the person opened or closed, so the redraws of a running reply keep them. By call and
 * by what it ran: some servers number their calls from one again in every reply.
 */
const opened = new Map<string, boolean>();

/** The row of the run of `ran`, and what it opens on. `open` is how it starts, until the person chooses. */
export function runRow(callId: string, ran: string, open: boolean, row: (Node | null)[], body: HTMLElement | null): HTMLElement {
  const key = `${callId} ${ran}`;
  const details = h('details', { class: 'run-code', open: opened.get(key) ?? open }, h('summary', { class: 'run-head' }, row), body);
  details.querySelector('summary')!.addEventListener('click', () => opened.set(key, !details.open));
  return details;
}

/** `ToolError::ConnectorDisabled`; what follows it in a step is for the assistant. */
const CONNECTION_OFF = 'This connection is off. To use it, turn it on in Connections.';

/** What went wrong in the app's own sentences, where it has them. */
export function ownWords(output: string): HTMLElement | null {
  const said = output.startsWith(CONNECTION_OFF) ? [CONNECTION_OFF] : searchReasons(output);
  return said && h('div', {}, ...said.map((sentence) => h('p', { class: 'app-text' }, sentence)));
}

/** How a run ended, or the loader while it goes on. */
export function runStatus(part: Extract<Part, { kind: 'tool' }>, report: RunReport | null, running: boolean): HTMLElement | null {
  if (running) return activity('tool');
  if (wasStopped(part)) return null;
  const title = report?.exit_code != null ? `Exit code ${report.exit_code}` : undefined;
  switch (runEnd(part, report)) {
    case 'timed-out':
      return h('span', { class: 'step-badge app-text' }, 'timed out');
    case 'failed':
      return h('span', { class: 'step-badge app-text', title }, 'Failed');
    case 'nothing':
      return h('span', { class: 'step-badge quiet app-text', title }, 'No output');
    default:
      return h('span', { class: 'run-ok' }, icon('check', 14));
  }
}

/** What a run printed. The streams are named only with advanced options on. */
export function runOutput(report: RunReport, failed: boolean): HTMLElement | null {
  const out = streams(report);
  if (!out.length) return null;
  return h(
    'div',
    { class: `run-streams no-translate${failed ? ' failed' : ''}` },
    out.map((key) => h('div', { class: `run-${key}` }, showAdvanced.get() ? h('small', {}, key) : null, h('pre', {}, report[key].trimEnd())))
  );
}

/** A shell command: the command, what it printed and how it ended. `open` shows the output at once. */
export function renderCommand(part: Extract<Part, { kind: 'tool' }>, running: boolean, open: boolean): HTMLElement {
  const report = parseRunReport(part.output);
  const failed = !running && callFailed(part);
  const stopped = stoppedAs(part);
  const command = argumentHint({ command: part.arguments.command, script: part.arguments.script });
  const body = running
    ? null
    : report
      ? (runOutput(report, failed) ?? h('p', { class: 'run-note muted app-text' }, 'It printed nothing.'))
      : // What the tool said instead of a report: refused, stopped or out of time.
        h('div', { class: 'run-streams' }, stopped ? h('p', { class: 'run-note muted app-text' }, stopped.note) : (ownWords(part.output ?? '') ?? h('pre', { class: failed ? 'run-stderr' : '' }, part.output ?? '')));
  return h(
    'div',
    { class: `run-card${failed ? ' failed' : ''}` },
    runRow(part.callId, command, open, [icon('terminal', 15), h('code', { class: 'run-command no-translate', dir: 'ltr' }, command), h('span', { class: 'spacer' }), runStatus(part, report, running)], body)
  );
}
