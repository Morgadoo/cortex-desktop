/** A conversation's transcript: tool steps, results, reasoning and the parts of an answer (user turns are in user-turn.ts). */
import { htmlWrite } from '../canvas/app-files';
import { htmlCard, previewHtml } from '../canvas/html-preview';
import { renderTodo, TODO_TOOLS } from './todo-cards';
import { api, type Part } from '../core/api';
import { renderPageView } from './coderun';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { activity } from '../ui/activity';
import { markdown } from '../ui/markdown';
import { keepTicks } from './ticks';
import { state, workerStatus, navigate } from '../core/state';
import { elapsed } from '../ui/loader';
import { openLibrary } from '../core/library';
import { editCount, renderCanvasCard } from '../canvas/canvas';
import { canvasStandsAlone, savesCanvas, stepTool } from '../canvas/canvas-state';
import { renderMcpView, showsView } from '../canvas/mcp-view';
import '../canvas/diagrams';
import { renderCodeRun, renderImage, renderVideo } from './coderun';
import { renderCommand, RUN_COMMAND } from './run-output';
import { renderPlanStep } from './plan-panel';
import { diffLines } from './changes';
import { modal } from '../ui/overlay';
import { button, modalHeader } from '../ui/ui';
import { argumentHint, asksNow, awaitsApproval, FAILED_RUN_LABELS, iconOf, RUN_LABELS, toolLabel, wantsLabel } from './tool-labels';
import { showAdvanced } from '../core/prefs';
import { type PluralForms, plural } from '../core/plural';
import { collapseActivity, lastShown, leavesOut } from './simple-mode';
import { hidePseudoCalls } from './pseudo-calls';
import { wasStopped } from './run-report';
import { isShowCall, renderWidget, showStandsAlone, widgetText } from './widgets';
import { translate } from '../core/i18n';
import { CORRECTED_NOTICE } from './route-reason';
import { fromWikipedia, searchReasons } from './search-notice';
import { renderTrial, trialTime } from './trial-view';

/**
 * How long each step of a conversation's latest reply took, by its position in the reply's parts.
 * Measured while the reply streams and kept for the session, so "Thought for 3s" survives the
 * reload from disk.
 */
export const stepDurations = new Map<string, number[]>();

/**
 * Whether the user opened or closed an activity group, and whether the group was still running
 * when they did. A choice made while the model works lasts until its result arrives, so finished
 * steps always fold away under the answer; a choice made afterwards sticks.
 */
const groupOpen = new Map<string, { open: boolean; running: boolean }>();

export function recordStepTimes(conversationId: string, startedAt: number[], endedAt: number[]) {
  stepDurations.set(
    conversationId,
    startedAt.map((start, i) => Math.max(0, (endedAt[i] ?? Date.now()) - start))
  );
}

export function seconds(ms: number | undefined): string {
  if (ms === undefined || ms < 950) return '';
  const s = Math.round(ms / 1000);
  return s < 60 ? `${s}s` : `${Math.floor(s / 60)}m ${s % 60}s`;
}

export function thoughtTitle(ms: number | undefined): string {
  const took = seconds(ms);
  return took ? `Thought for ${took}` : 'Thought';
}

export function host(url: string): string {
  try {
    return new URL(url).hostname.replace(/^www\./, '');
  } catch {
    return url;
  }
}

/** A page known only by its URL reads as its path; the host is in its own column. */
function pagePath(url: string): string {
  try {
    const u = new URL(url);
    const path = decodeURIComponent(u.pathname).replace(/\/$/, '');
    return path ? `${path}${u.search}` : u.hostname;
  } catch {
    return url;
  }
}

interface ResultRow {
  title: string;
  source: string;
  href?: string;
}

/** Turns a structured tool result into rows for a results card; null when it has no list shape. */
export function resultRows(part: Extract<Part, { kind: 'tool' }>): { heading: string; rows: ResultRow[] } | null {
  // The tools a look-up found are names for the model, not for the person: they stay in the details.
  if (part.output === null || part.isError || part.name === 'find_tools') return null;
  let value: unknown;
  try {
    value = JSON.parse(part.output);
  } catch {
    value = null;
  }
  const query = argumentHint(part.arguments);
  if (value && typeof value === 'object') {
    const record = value as Record<string, unknown>;
    // One fetched page: { title, url, content, ... }.
    if (typeof record.url === 'string' && typeof record.title === 'string' && record.title) {
      return { heading: '', rows: [{ title: record.title, source: host(record.url), href: record.url }] };
    }
    const list = ['results', 'passages', 'items', 'matches', 'links', 'files'].map((k) => record[k]).find(Array.isArray) as unknown[] | undefined;
    if (list) {
      const rows = list
        .filter((x): x is Record<string, unknown> => Boolean(x) && typeof x === 'object')
        .map((x) => {
          const href = [x.url, x.href, x.link].find((v): v is string => typeof v === 'string');
          const path = typeof x.path === 'string' ? x.path : '';
          // A search_project hit from a chat: what was said, and the chat it is in.
          if (typeof x.chat === 'string' && typeof x.text === 'string') return { title: x.text, source: typeof x.title === 'string' ? x.title : '', href };
          const title = [x.title, x.document, x.name, x.text, path, href].find((v): v is string => typeof v === 'string' && v.length > 0) ?? '';
          const source = href ? host(href) : typeof x.library === 'string' ? x.library : path ? (path.split(/[\\/]/).slice(-2, -1)[0] ?? '') : '';
          return { title, source, href };
        })
        .filter((r) => r.title);
      if (rows.length) return { heading: query, rows };
    }
  }
  // A fetched or browsed page: show the page itself as the one result.
  const url = typeof part.arguments.url === 'string' ? part.arguments.url : null;
  if (url) {
    const titleMatch = part.output.match(/^(?:#\s*|Title:\s*)(.+)$/m);
    return { heading: '', rows: [{ title: titleMatch?.[1]?.trim() || pagePath(url), source: host(url), href: url }] };
  }
  return null;
}

function renderResults(results: { heading: string; rows: ResultRow[] }): HTMLElement {
  const shown = results.rows.slice(0, 8);
  return h(
    'div',
    { class: 'results-card' },
    results.heading ? h('div', { class: 'results-head' }, icon('search', 15), h('span', { class: 'results-query' }, results.heading), h('span', { class: 'muted app-text' }, plural(results.rows.length, RESULTS))) : null,
    shown.map((row) =>
      h(
        row.href ? 'a' : 'div',
        { class: 'result-row', ...(row.href ? { href: row.href, target: '_blank', rel: 'noopener noreferrer' } : {}) },
        icon(row.href ? 'globe' : 'file', 15),
        h('span', { class: 'result-title' }, row.title),
        h('span', { class: 'result-source' }, row.source)
      )
    ),
    results.rows.length > shown.length ? h('div', { class: 'result-more muted' }, `and ${results.rows.length - shown.length} more`) : null
  );
}

const RESULTS = { one: '{0} result', other: '{0} results' };

/** A tool's label as separate texts ("Files", " · ", "Read a file"), each translated on its own. */
function labelNodes(label: { connector: string; action: string }): HTMLElement[] {
  const action = h('span', {}, label.action);
  return label.connector ? [h('span', {}, label.connector), h('span', {}, ' · '), action] : [action];
}

/** A run of searches only Wikipedia answered. */
const WIKIPEDIA_RUN: PluralForms = { one: 'Searched Wikipedia · {0} query', other: 'Searched Wikipedia · {0} queries' };

const FAILED_COUNT = { one: '{0} step failed', other: '{0} steps failed' };

/** The badge of a call that ended badly: red when it failed, quiet when the person stopped it. */
function problemBadge(part: Extract<Part, { kind: 'tool' }>): HTMLElement | null {
  if (wasStopped(part)) return h('span', { class: 'step-badge quiet app-text' }, 'Not finished');
  return part.isError ? h('span', { class: 'step-badge app-text' }, 'Failed') : null;
}

/** One table row per call: the page or file it touched, or the query and its top hits. `quiet`: the run's title already says that every call failed. */
function runRows(part: Extract<Part, { kind: 'tool' }>, running: boolean, quiet: boolean): HTMLElement[] {
  const results = resultRows(part);
  const status = running ? h('span', { class: 'step-icon inline' }, activity('tool', 14)) : quiet ? null : problemBadge(part);
  if (results?.heading) {
    return [
      h(
        'div',
        { class: 'results-head' },
        icon('search', 15),
        h('span', { class: 'results-query' }, results.heading),
        fromWikipedia(part) ? h('span', { class: 'muted app-text' }, 'From Wikipedia') : null,
        h('span', { class: 'muted app-text' }, plural(results.rows.length, RESULTS))
      ),
      ...results.rows
        .slice(0, 3)
        .map((row) =>
          h(
            row.href ? 'a' : 'div',
            { class: 'result-row', ...(row.href ? { href: row.href, target: '_blank', rel: 'noopener noreferrer' } : {}) },
            icon(row.href ? 'globe' : 'file', 15),
            h('span', { class: 'result-title' }, row.title),
            h('span', { class: 'result-source' }, row.source)
          )
        ),
    ];
  }
  const row = results?.rows[0];
  const argument = argumentHint(part.arguments);
  // With nothing telling in its arguments, the row names the tool: the app's text, translated.
  const hint = argument || toolLabel(stepTool(part)).action;
  const href = row?.href ?? (typeof part.arguments.url === 'string' ? part.arguments.url : undefined);
  return [
    h(
      href ? 'a' : 'div',
      { class: 'result-row', ...(href ? { href, target: '_blank', rel: 'noopener noreferrer' } : {}) },
      icon(href ? 'globe' : toolLabel(stepTool(part)).icon, 15),
      h('span', { class: `result-title${running ? ' shimmer' : ''}${row?.title || argument ? '' : ' app-text'}` }, row?.title ?? hint),
      status,
      h('span', { class: 'result-source' }, row?.source ?? (href ? host(href) : ''))
    ),
  ];
}
/** What went wrong in a call: the app's own sentences where it has them, else the program's words. */
function errorText(output: string, most: number): HTMLElement {
  const reasons = searchReasons(output);
  if (reasons) return h('div', { class: 'app-text' }, ...reasons.map((reason) => h('p', {}, reason)));
  return h('pre', { class: 'step-pre' }, output.length > most ? `${output.slice(0, most)}\n…` : output);
}
/** What opens under a run of calls: with advanced options each call as it was made, else why the failed ones failed. */
function runDetails(run: Extract<Part, { kind: 'tool' }>[], advanced: boolean): HTMLElement {
  const text = (output: string) => errorText(output, 3000);
  const details = h('details', { class: 'step-raw' }, h('summary', { class: 'app-text' }, advanced ? 'Details' : 'Error details'));
  if (!advanced) details.append(...[...new Set(run.filter((p) => p.isError && !wasStopped(p)).map((p) => p.output ?? ''))].map(text));
  else
    run.forEach((p, i) => {
      details.append(h('div', { class: 'step-label app-text' }, `Call ${i + 1}`), h('pre', { class: 'step-pre' }, JSON.stringify(p.arguments, null, 2)), p.output === null ? '' : text(p.output));
    });
  return details;
}

function renderToolRun(run: Extract<Part, { kind: 'tool' }>[], live: boolean, duration: number | undefined, chat: string): HTMLElement {
  const first = run[0]!;
  const pending = run.find((p) => waiting(p, live));
  const running = live && run.some((p) => p.output === null);
  const label = pending ? stepLabel(pending, live) : toolLabel(stepTool(first), running);
  const wikipedia = run.every(fromWikipedia);
  const undone = run.filter((p) => p.isError).length;
  const failed = undone - run.filter(wasStopped).length;
  const forms = wikipedia ? WIKIPEDIA_RUN : RUN_LABELS[stepTool(first)];
  const allFailed = !pending && !running && failed === run.length ? FAILED_RUN_LABELS[stepTool(first)] : undefined;
  // The label and the count apart, so the page translates the label (a bare "×2" is no text). A
  // count says what was done: the calls that failed or were stopped have a badge instead.
  const title = allFailed ? [plural(failed, allFailed)] : pending ? labelNodes(label) : forms ? [plural(run.length - undone || run.length, forms)] : [...labelNodes(label), ` ×${run.length}`];
  const commands = first.name === RUN_COMMAND;
  return h(
    'div',
    { class: 'step' },
    h(
      'div',
      { class: 'step-row' },
      h('span', { class: 'step-icon' }, running ? activity('tool') : icon(allFailed ? 'close' : label.icon, 16)),
      h('span', { class: `step-title${allFailed ? ' failed' : ''}` }, ...title),
      failed && !allFailed ? h('span', { class: 'step-badge' }, failed === run.length ? 'Failed' : plural(failed, FAILED_COUNT)) : null,
      running && stepTool(first) === 'canvas_try' ? trialTime(duration) : seconds(duration) ? h('span', { class: 'step-time' }, seconds(duration)) : null,
      // What was made is one click away.
      first.name === 'schedule_task' && !running && !pending && failed < run.length ? button({ variant: 'link', size: 'sm', label: 'Open Routines', onClick: () => navigate({ kind: 'page', page: 'scheduled' }) }) : null
    ),
    commands
      ? h(
          'div',
          { class: 'step-content run-list' },
          run.map((p) => renderCommand(p, live && p.output === null, false))
        )
      : stepTool(first) === 'canvas_try'
        ? h(
            'div',
            { class: 'step-content' },
            run.map((p) => renderTrial(p, live && p.output === null, chat))
          )
        : h(
            'div',
            { class: 'step-content' },
            h(
              'div',
              { class: 'results-card' },
              run.flatMap((p) => runRows(p, live && p.output === null, !!allFailed))
            )
          ),
    showAdvanced.get() || (failed && !commands) ? h('div', { class: 'step-content' }, runDetails(run, showAdvanced.get())) : null
  );
}

interface WorkerReport {
  title: string;
  status: string;
  report: string;
  steps: number;
}

/** A `delegate` call: one row per sub-agent, live while they work, with their reports after. */
function renderDelegate(part: Extract<Part, { kind: 'tool' }>, live: boolean, duration: number | undefined): HTMLElement {
  const tasks = Array.isArray(part.arguments.tasks) ? (part.arguments.tasks as { title?: string; instructions?: string }[]) : [];
  let reports: WorkerReport[] = [];
  try {
    reports = part.output ? ((JSON.parse(part.output) as { reports: WorkerReport[] }).reports ?? []) : [];
  } catch {
    reports = [];
  }
  const progress = state.subagents.get(part.callId) ?? [];
  const running = live && part.output === null;
  const doneCount = reports.filter((r) => r.status === 'done').length || progress.filter((p) => p?.status === 'done').length;
  const mode = typeof part.arguments.mode === 'string' ? part.arguments.mode : 'parallel';
  // A debate's second round comes after the tasks, one row per member.
  const count = Math.max(tasks.length, reports.length, progress.length);
  const rows = Array.from({ length: count }, (_, i) => {
    const task: { title?: string; instructions?: string } = tasks[i] ?? { title: reports[i]?.title ?? progress[i]?.title, instructions: 'Answers the other members’ first answers.' };
    const report = reports[i];
    const now = progress[i];
    const status = workerStatus(running, report?.status, now?.status);
    const statusIcon = status === 'done' ? icon('checkCircle', 16) : status === 'failed' ? icon('close', 16) : h('span', { class: 'step-icon inline' }, activity('task', 15));
    const row = h('details', { class: `worker worker-${status}` });
    row.append(
      h(
        'summary',
        {},
        h('span', { class: 'worker-status app-text', title: status === 'done' ? 'Done' : status === 'failed' ? 'Failed' : 'Running' }, statusIcon),
        h('span', { class: 'worker-title' }, task.title ?? `Task ${i + 1}`),
        h('span', { class: `worker-activity muted${report || !now ? ' app-text' : ''}` }, report ? plural(report.steps, { one: '{0} step', other: '{0} steps' }) : now && now.status === status ? now.activity : running ? 'Waiting' : '')
      )
    );
    const body = h('div', { class: 'worker-body' }, h('div', { class: 'step-label app-text' }, 'Task'), h('p', { class: 'muted' }, task.instructions ?? ''));
    if (report) {
      const md = h('div', { class: 'markdown small' });
      md.append(markdown(report.report));
      const steps = button({ variant: 'link', size: 'sm', icon: 'chevronRight', label: 'View every step', onClick: () => void showWorkerSteps(part.callId, i, task.title ?? `Task ${i + 1}`) });
      steps.classList.add('app-text');
      body.append(h('div', { class: 'step-label app-text' }, 'Report'), md, steps);
    }
    row.append(body);
    return row;
  });
  return h(
    'div',
    { class: 'step' },
    h(
      'div',
      { class: 'step-row' },
      h('span', { class: 'step-icon' }, running ? activity('tool') : icon('workflow', 16)),
      h(
        'span',
        { class: 'step-title' },
        running
          ? plural(tasks.length, mode === 'sequential' ? RUNNING_TURNS : mode === 'debate' ? RUNNING_DEBATE : RUNNING_PARALLEL)
          : [plural(tasks.length, mode === 'debate' ? RAN_DEBATE : mode === 'sequential' ? RAN_TURNS : RAN), ' · ', plural(doneCount, { one: '{0} reported', other: '{0} reported' })]
      ),
      running && duration !== undefined ? elapsed(Date.now() - duration, 1000) : seconds(duration) ? h('span', { class: 'step-time' }, seconds(duration)) : null
    ),
    h('div', { class: 'step-content' }, h('div', { class: 'workers' }, rows))
  );
}

/** A sub-agent's transcript: each tool it called, with what came back, then its report. */
export async function showWorkerSteps(callId: string, index: number, title: string) {
  const steps = await api.subagentTranscript(callId, index).catch(() => []);
  void modal((close) =>
    h(
      'div',
      { class: 'dialog-small wide worker-steps' },
      modalHeader(h('h2', { class: 'no-translate' }, title), close, { flush: true }),
      steps.length
        ? h(
            'div',
            { class: 'timeline' },
            steps.map((s, n) =>
              s.kind === 'call'
                ? h(
                    'details',
                    { class: `worker-step${s.isError ? ' failed' : ''}` },
                    h('summary', {}, h('span', { class: 'muted' }, `${n + 1}.`), icon(toolLabel(s.tool).icon, 15), h('strong', {}, toolLabel(s.tool).action), h('span', { class: 'muted worker-step-input' }, s.input)),
                    h('pre', { class: 'step-pre' }, s.output)
                  )
                : h('div', { class: 'worker-step report' }, h('div', { class: 'step-label' }, 'Report'), markdown(s.output))
            )
          )
        : h('p', { class: 'muted' }, 'The steps of this worker were not kept (it ran before this version).')
    )
  );
}

/** A step's label: what it wants to do while its approval card waits (U2-05), what it is doing, else what it did. */
function stepLabel(part: Extract<Part, { kind: 'tool' }>, live: boolean): ReturnType<typeof toolLabel> {
  const label = fromWikipedia(part) ? { ...toolLabel(part.name), action: 'Searched Wikipedia' } : toolLabel(stepTool(part), live && part.output === null);
  return waiting(part, live) ? { ...label, connector: '', action: wantsLabel(part.name) } : label;
}

/** Whether `part` has not run yet because its approval card waits. */
function waiting(part: Extract<Part, { kind: 'tool' }>, live: boolean): boolean {
  return live && part.output === null && awaitsApproval(part, state.approvals);
}

function renderToolStep(part: Extract<Part, { kind: 'tool' }>, live: boolean, duration: number | undefined, chat: string): HTMLElement {
  if (part.name === 'delegate') return renderDelegate(part, live, duration);
  const running = live && part.output === null;
  const failed = part.isError && !wasStopped(part);
  const failedForms = failed && !running ? FAILED_RUN_LABELS[stepTool(part)] : undefined;
  // A failed edit says so in its title, not "Edited a file" with a badge beside it.
  const label = failedForms ? { connector: '', action: plural(1, failedForms), icon: 'close' } : stepLabel(part, live);
  const command = part.name === RUN_COMMAND;
  // The words a look-up searched for are the model's own.
  const hint = part.name === 'find_tools' ? '' : argumentHint(part.arguments);
  const trying = stepTool(part) === 'canvas_try';
  const step = h('div', { class: `step${failed ? ' step-error' : ''}` });
  step.append(
    h(
      'div',
      { class: 'step-row' },
      h('span', { class: 'step-icon' }, running ? activity('tool') : icon(label.icon, 16)),
      h('span', { class: `step-title${running ? ' shimmer' : ''}` }, ...labelNodes(label)),
      hint && !resultRows(part)?.heading ? h('span', { class: `step-hint${command ? ' when-closed' : ''}` }, hint) : null,
      failedForms ? null : problemBadge(part),
      trying && running ? trialTime(duration) : seconds(duration) ? h('span', { class: 'step-time' }, seconds(duration)) : null
    )
  );
  if (command) {
    step.append(h('div', { class: 'step-content' }, renderCommand(part, running, true)));
    // The card says all a person needs: the call as it was made is an advanced detail.
    if (!showAdvanced.get()) return step;
  }
  const trial = trying ? renderTrial(part, running, chat) : null;
  if (trial) step.append(h('div', { class: 'step-content' }, trial));
  const results = resultRows(part);
  if (results) {
    step.append(h('div', { class: 'step-content' }, renderResults(results)));
  }
  // A file edit reads best as the lines it took out and put in.
  const before = part.arguments.old_string;
  const after = part.arguments.new_string;
  if (part.name === 'filesystem__fs_edit' && typeof before === 'string' && typeof after === 'string') {
    const lines = [...before.split('\n').map((l) => `-${l}`), ...after.split('\n').map((l) => `+${l}`)];
    step.append(h('div', { class: 'step-content' }, diffLines(lines.length > 80 ? [...lines.slice(0, 80), ` … ${lines.length - 80} more lines`] : lines, String(part.arguments.path ?? ''))));
  }
  // A whole-file write shows what it changed (the tool reports the diff), or a new file's lines.
  if (part.name === 'filesystem__fs_write' && part.output && !part.isError) {
    let written: { diff?: string; created?: boolean } = {};
    try {
      written = JSON.parse(part.output) as typeof written;
    } catch {
      written = {};
    }
    const content = typeof part.arguments.content === 'string' ? part.arguments.content : '';
    const lines = written.diff && written.diff !== 'unchanged' ? written.diff.split('\n').filter((l) => !l.startsWith('---') && !l.startsWith('+++')) : written.created ? content.split('\n').map((l) => `+${l}`) : [];
    if (lines.length) step.append(h('div', { class: 'step-content' }, diffLines(lines.length > 80 ? [...lines.slice(0, 80), ` … ${lines.length - 80} more lines`] : lines, String(part.arguments.path ?? ''))));
  }
  // The raw call is an advanced detail, as a command's is. What went wrong is for everyone.
  const advanced = showAdvanced.get();
  if (!advanced && !failed) return step;
  const raw = h('details', { class: 'step-raw' });
  const args = advanced ? JSON.stringify(part.arguments, null, 2) : '{}';
  raw.append(h('summary', { class: 'app-text' }, results ? 'Details' : failed ? 'Error details' : 'Input and result'));
  if (args !== '{}') raw.append(h('div', { class: 'step-label app-text' }, 'Input'), h('pre', { class: 'step-pre' }, args));
  if (part.output !== null) {
    raw.append(advanced ? h('div', { class: 'step-label app-text' }, failed ? 'Error' : 'Result') : '', errorText(part.output, 6000));
  }
  if (args !== '{}' || part.output !== null) step.append(h('div', { class: 'step-content' }, raw));
  return step;
}

/** Thoughts the person opened, by group and step, so a redraw while it streams keeps them open. */
const thoughtsOpen = new Set<string>();

/**
 * A thought among other steps: its title, and the model's raw thinking folded under it (change
 * `parallel-work-clarity`): a reasoning model's notes to itself are long and in its own words, so
 * they open only when the person asks.
 */
function renderReasoning(text: string, live: boolean, duration: number | undefined, key: string): HTMLElement {
  const raw = h('details', { class: 'step-raw reasoning-raw', open: thoughtsOpen.has(key) });
  raw.addEventListener('toggle', () => (raw.open ? thoughtsOpen.add(key) : thoughtsOpen.delete(key)));
  raw.append(h('summary', { class: 'app-text' }, 'Show the thinking'), h('div', { class: 'reasoning-text' }, text.trim()));
  return h(
    'div',
    { class: 'step' },
    h('div', { class: 'step-row' }, h('span', { class: 'step-icon' }, live ? activity('thinking') : icon('checkCircle', 16)), h('span', { class: `step-title${live ? ' shimmer' : ''}` }, live ? 'Thinking' : thoughtTitle(duration))),
    h('div', { class: 'step-content' }, raw)
  );
}

/** What each kind of tool call counts as in a group's header. */
const KINDS: [RegExp, PluralForms][] = [
  [/^web_search$/, { one: '{0} search', other: '{0} searches' }],
  // A search that reached only Wikipedia, so the folded line says so.
  [/^web_search:wikipedia$/, { one: '{0} Wikipedia search', other: '{0} Wikipedia searches' }],
  [/^browser__/, { one: '{0} page', other: '{0} pages' }],
  [/^filesystem__fs_(read|search)$/, { one: '{0} file lookup', other: '{0} file lookups' }],
  [/^filesystem__fs_(write|edit)$/, { one: '{0} file change', other: '{0} file changes' }],
  [/^bash__/, { one: '{0} command', other: '{0} commands' }],
  [/^(remember|forget)$/, { one: '{0} memory update', other: '{0} memory updates' }],
  [/^use_skill$/, { one: '{0} skill', other: '{0} skills' }],
  [/^delegate$/, { one: '{0} sub-agent run', other: '{0} sub-agent runs' }],
  [/^update_plan$/, { one: '{0} plan update', other: '{0} plan updates' }],
  [/^search_library$/, { one: '{0} library search', other: '{0} library searches' }],
  [/^search_project$/, { one: '{0} project search', other: '{0} project searches' }],
];

/** A sub-agent step's title, by how the sub-agents ran. */
const RUNNING_PARALLEL = { one: 'Running a sub-agent', other: 'Running {0} sub-agents in parallel' };
const RUNNING_TURNS = { one: 'Running a sub-agent', other: 'Running {0} sub-agents one after another' };
const RUNNING_DEBATE = { one: 'Running a sub-agent', other: '{0} agents debating' };
const RAN = { one: 'Ran a sub-agent', other: 'Ran {0} sub-agents' };
const RAN_TURNS = { one: 'Ran a sub-agent in turn', other: 'Ran {0} sub-agents in turn' };
const RAN_DEBATE = { one: 'Ran a sub-agent in a two-round debate', other: 'Ran {0} sub-agents in a two-round debate' };

/** The header of a collapsed activity group: how much of what was done, e.g. "12 searches · 30 pages". */
/** "Created index.html" or "Edited cart.py", as Vibe names file steps; null for other tools. */
function fileAction(part: Extract<Part, { kind: 'tool' }>): string | null {
  if (savesCanvas(part) && part.isError) return 'Tried to save an artifact';
  if (part.name !== 'filesystem__fs_write' && part.name !== 'filesystem__fs_edit') return null;
  const path = typeof part.arguments.path === 'string' ? part.arguments.path : '';
  const file = path.split(/[\\/]/).filter(Boolean).pop();
  if (!file) return null;
  if (part.output === null) return part.name === 'filesystem__fs_write' ? `Writing ${file}` : `Editing ${file}`;
  if (part.isError) return null;
  let created = false;
  try {
    created = Boolean((JSON.parse(part.output) as { created?: boolean }).created);
  } catch {
    created = false;
  }
  return part.name === 'filesystem__fs_edit' ? `Edited ${file}` : created ? `Created ${file}` : `Wrote ${file}`;
}

/**
 * The header of an activity group, as phrases each translated whole and shown with " · " between
 * them: "2 searches", "1 page".
 */
function groupSummary(parts: Part[], live: boolean): string[] {
  const last = parts[parts.length - 1];
  if (!last) return [];
  if (live) {
    const running = parts.filter((p) => p.kind === 'tool' && p.output === null).length;
    if (running > 1) return [plural(running, { one: 'Running {0} action', other: 'Running {0} actions' })];
    return [last.kind === 'tool' && last.output === null ? stepLabel(last, live).action : last.kind === 'reasoning' ? 'Thinking' : 'Working'];
  }
  const tools = parts.filter((p): p is Extract<Part, { kind: 'tool' }> => p.kind === 'tool');
  if (!tools.length) {
    // "Thought for 4s", from the time measured while it streamed or the one stored with it.
    const ms = parts.reduce((n, p) => n + (p.kind === 'reasoning' ? (p.ms ?? 0) : 0), 0);
    return [thoughtTitle(ms)];
  }
  if (tools.length === 1) return [fileAction(tools[0]!) ?? stepLabel(tools[0]!, false).action];
  const counts = new Map<string, number>();
  let other = 0;
  const others: string[] = [];
  for (const t of tools) {
    const kind = KINDS.find(([re]) => re.test(fromWikipedia(t) ? 'web_search:wikipedia' : t.name));
    if (kind) counts.set(kind[1].one, (counts.get(kind[1].one) ?? 0) + 1);
    else {
      other += 1;
      const label = fileAction(t) ?? toolLabel(stepTool(t)).action;
      if (!others.includes(label)) others.push(label);
    }
  }
  const labels = KINDS.filter(([, forms]) => counts.has(forms.one)).map(([, forms]) => plural(counts.get(forms.one)!, forms));
  // A few different steps read better by name ("Read the calendar · Sent an email") than as a count,
  // and a line of only other steps starts with the first one's.
  if (other && others.length <= 2) labels.push(...others);
  else if (other && !labels.length) labels.push(others[0]!, plural(other - 1, { one: '{0} other step', other: '{0} other steps' }));
  else if (other) labels.push(plural(other, { one: '{0} other step', other: '{0} other steps' }));
  return labels.slice(0, 3);
}

/** A run of activity steps, or one part shown on its own (text, a card, a pill, a notice). */
export type Segment = { kind: 'part'; index: number } | { kind: 'group'; indices: number[] };

/** Parts shown on their own, not folded into an activity group. */
function standalone(part: Part): boolean {
  if (part.kind === 'text' || part.kind === 'notice') return true;
  if (part.kind !== 'tool') return false;
  // A failed edit saved nothing: it stays in the activity list with its error, not as a card.
  if (part.name === 'canvas') return savesCanvas(part) && !(part.isError && editCount(part.arguments));
  // A tool whose MCP server shows an interface (R6.10): the interface stands in the answer.
  if (htmlWrite(part) || showsView(part)) return true;
  return ['browser_view', 'browser_act', 'generate_image', 'generate_video', 'make_animation', 'run_code', ...KNOWLEDGE_TOOLS, ...TODO_TOOLS].includes(part.name);
}

/** The parts cut into what is drawn: each run of activity is one group, the rest stand alone. */
export function segmentParts(parts: Part[]): Segment[] {
  const out: Segment[] = [];
  let group: number[] | null = null;
  parts.forEach((part, i) => {
    if (leavesOut(part, showAdvanced.get())) return;
    // An answer widget stands in the answer; a refused one only if nothing replaced it.
    const alone = isShowCall(part) ? showStandsAlone(parts, i) : standalone(part) && (part.kind !== 'tool' || part.name !== 'canvas' || canvasStandsAlone(parts, i));
    if (alone) {
      group = null;
      out.push({ kind: 'part', index: i });
      return;
    }
    if (!group) {
      group = [];
      out.push({ kind: 'group', indices: group });
    }
    group.push(i);
  });
  return out;
}

/**
 * Sentences the backend writes in English, listed so the string catalog carries them and the window shows them
 * translated (a Rust test in `local_models/gpu/tests.rs` checks the wording matches).
 */
export const BACKEND_NOTICES = [
  'The graphics card has no room for this model now, so it runs on the processor and answers more slowly.',
  'Another chat is still answering with a different model on this computer. Try again when it finishes.',
] as const;

/** One part shown on its own. A text part is drawn whole; the live turn draws its text block by block. */
export function renderStandalone(part: Part, live: boolean, conversationId: string): HTMLElement {
  if (part.kind === 'text') return h('div', { class: 'markdown' }, markdown(hidePseudoCalls(part.text), { fold: true }));
  if (part.kind === 'notice') {
    if (/^(Allowed|Blocked) automatically: /.test(part.text)) {
      return h('span', { class: part.text.startsWith('Blocked') ? 'step-badge' : 'step-badge auto-allowed' }, icon('shield', 14), part.text);
    }
    // Inline, as in Vibe 3.1.0: what happened to the reply stays with it.
    // The engine's notes on how the reply went on (`rendering.rs`), in the transcript's own words.
    if (part.text === 'You continued') return h('div', { class: 'notice-line quiet' }, icon('retry', 14), h('span', {}, 'You continued'));
    if (part.text === 'Cortex asked for one more check before the end') return h('div', { class: 'notice-line quiet' }, icon('check', 14), h('span', {}, 'Cortex asked for one more check before the end'));
    // Good news, not a warning.
    if (part.text.startsWith(CORRECTED_NOTICE.replace('{0}', ''))) return h('div', { class: 'notice-line quiet' }, icon('check', 14), h('span', {}, part.text));
    return h('div', { class: 'notice-line' }, icon('wait', 14), h('span', {}, part.text));
  }
  if (part.kind !== 'tool') return h('div', {});
  const html = htmlWrite(part);
  if (html)
    return h(
      'div',
      { class: 'canvas-step' },
      renderToolStep(part, live, undefined, conversationId),
      htmlCard(html.title, () => previewHtml(html.content, html.title))
    );
  if (part.name === 'canvas') return renderCanvasCard(part, live);
  if (isShowCall(part)) return renderWidget(part, conversationId);
  if (showsView(part)) return renderMcpView(part, live, conversationId);
  if (part.name === 'browser_view' || part.name === 'browser_act') return renderPageView(part, live, conversationId);
  if (part.name === 'generate_image') return renderImage(part, live, conversationId);
  if (part.name === 'generate_video' || part.name === 'make_animation') return renderVideo(part, live, conversationId);
  // Knowledge read and written shows as pills in the answer (Vibe's knowledge pills).
  if (KNOWLEDGE_TOOLS.includes(part.name)) return knowledgePill(part);
  // What it did to the task list stands in the answer too, with Undo (R4.9).
  if (TODO_TOOLS.includes(part.name)) return renderTodo(part);
  return renderCodeRun(part, live, conversationId);
}

/**
 * One run of activity, open while it is happening and folded under its last step once the answer
 * follows. `groupIndex` counts the groups before it, for remembering the user's open or close.
 */
export function renderGroup(parts: Part[], indices: number[], live: boolean, key: string, groupIndex: number, durations: number[] = []): HTMLElement {
  const members = indices.map((i) => parts[i]!);
  const chat = key.split(':')[0]!;
  const newest = lastShown(parts, showAdvanced.get());
  const isTail = live && indices[indices.length - 1] === newest;
  const groupKey = `${key}:${groupIndex}`;
  const choice = groupOpen.get(groupKey);
  // A group that is only a thought stays folded while it streams: its title says "Thinking". So does one that asks: the question is on its card.
  const titled = members.every((p) => p.kind === 'reasoning') || asksNow(members[members.length - 1]);
  const open = choice && choice.running === isTail ? choice.open : isTail && !titled;
  const details = h('details', { class: 'activity', open });
  // The first event of a group drawn open is the app's own, and is no choice of the person.
  let drawn = open;
  details.addEventListener('toggle', () => {
    if (!drawn || !details.open) groupOpen.set(groupKey, { open: details.open, running: isTail });
    drawn = false;
  });
  const timeline = h('div', { class: 'timeline' });
  // Consecutive calls to the same tool read as one step with a table, not a repeated label.
  for (let j = 0; j < members.length; ) {
    const p = members[j]!;
    const index = indices[j]!;
    if (p.kind !== 'tool') {
      const stepLive = isTail && index === newest;
      // A group that is only a thought: its title names it, so the thought shows without a second one (D8).
      if (p.kind === 'reasoning' && members.length === 1) timeline.append(h('div', { class: 'step-content reasoning-text' }, p.text.trim()));
      else if (p.kind === 'reasoning') timeline.append(renderReasoning(p.text, stepLive, durations[index] ?? p.ms, `${groupKey}:${index}`));
      j += 1;
      continue;
    }
    let end = j + 1;
    while (p.name !== 'delegate' && end < members.length) {
      const next = members[end]!;
      if (next.kind !== 'tool' || stepTool(next) !== stepTool(p)) break;
      end += 1;
    }
    const run = members.slice(j, end) as Extract<Part, { kind: 'tool' }>[];
    const runDuration = indices.slice(j, end).reduce((sum, k) => sum + (durations[k] ?? 0), 0);
    // Of plans sent one after the other, the last one holds.
    if (p.name === 'update_plan') timeline.append(renderPlanStep(parts, indices[end - 1]!, live));
    else timeline.append(run.length === 1 ? renderToolStep(p, live, durations[index], chat) : renderToolRun(run, live, runDuration || undefined, chat));
    j = end;
  }
  // A single step gives the group its title, so the same words do not stand twice.
  const only = timeline.childElementCount === 1 ? timeline.querySelector<HTMLElement>(':scope > .step > .step-row') : null;
  // While it runs, it keeps its loader; one with something to open stays open under the group's title.
  if (only && isTail && !timeline.querySelector('.step-content')) return h('div', { class: 'activity single plain' }, ...only.childNodes);
  // An app being tried says by itself what goes on, so its title need not stand twice.
  const row = isTail && !members.every((p) => p.kind === 'tool' && stepTool(p) === 'canvas_try') ? null : only;
  if (row) {
    row.remove();
    row.querySelector('.step-icon')?.remove();
    const file = members.length === 1 && members[0]!.kind === 'tool' ? fileAction(members[0]!) : null;
    if (file) clear(row.querySelector<HTMLElement>('.step-title')!, file);
    // Nothing under it to open: a line, with no arrow that would do nothing.
    if (!timeline.querySelector('.step-content')) return h('div', { class: 'activity single plain' }, icon(iconOf(members[0]!), 16), ...row.childNodes);
    details.classList.add('single');
    details.append(h('summary', {}, [...row.childNodes]), timeline);
    return details;
  }
  details.append(
    h(
      'summary',
      {},
      // While it runs, a thought has no step row of its own: the title carries the loader (D3).
      isTail && members[members.length - 1]?.kind === 'reasoning' ? activity('thinking') : null,
      h(
        'span',
        { class: `activity-label${isTail ? ' shimmer' : ''}` },
        groupSummary(members, isTail).flatMap((phrase, i) => (i ? [' · ', h('span', {}, phrase)] : [h('span', {}, phrase)]))
      )
    ),
    timeline
  );
  return details;
}

/**
 * Text, and the activity between it, in the order the model produced them. Each run of activity
 * is one group: open while it is happening, folded under its last step once the answer follows.
 * In simple mode a finished answer has a single group, where its first activity was.
 */
export function renderParts(parts: Part[], live: boolean, key: string, durations: number[] = []): HTMLElement[] {
  const conversationId = key.split(':')[0] ?? '';
  let groups = 0;
  // In simple mode a finished answer's tools are one line (`simple-mode.ts`).
  const segments = live || showAdvanced.get() ? segmentParts(parts) : collapseActivity(segmentParts(parts));
  return segments.map((segment) => {
    if (segment.kind === 'group') return renderGroup(parts, segment.indices, live, key, groups++, durations);
    const el = renderStandalone(parts[segment.index]!, live, conversationId);
    const part = parts[segment.index]!;
    if (live && segment.index === parts.length - 1 && part.kind === 'text') el.classList.add('streaming');
    if (!live && part.kind === 'text') keepTicks(el, part, conversationId, Number(key.split(':')[1]));
    return el;
  });
}

const KNOWLEDGE_TOOLS = ['remember', 'forget', 'knowledge_write', 'knowledge_read'];

/** A knowledge page write, a whole sentence with or without the page's title. */
function knowledgeWrite(how: 'writing' | 'updated' | 'saved', title: string): string {
  if (how === 'writing') return title ? `Writing the knowledge page “${title}”` : 'Writing the knowledge page';
  if (how === 'updated') return title ? `Updated the knowledge page “${title}”` : 'Updated the knowledge page';
  return title ? `Saved the knowledge page “${title}”` : 'Saved the knowledge page';
}

/** A knowledge read or write as a pill in the answer; it opens the Knowledge page. */
function knowledgePill(part: Extract<Part, { kind: 'tool' }>): HTMLElement {
  const arg = (k: string) => String(part.arguments[k] ?? '').trim();
  const pending = part.output === null;
  const label = (() => {
    if (part.isError) return part.name === 'remember' || part.name === 'knowledge_write' ? `Not saved: ${(part.output ?? '').replace(/^Not saved: /, '').split('.')[0]}` : 'Could not read knowledge';
    switch (part.name) {
      case 'remember':
        return pending ? `Saving to knowledge: ${arg('fact')}` : `Saved to knowledge: ${arg('fact')}`;
      case 'forget':
        return pending ? 'Removing a fact' : 'Removed a fact from knowledge';
      case 'knowledge_write':
        return knowledgeWrite(pending ? 'writing' : arg('id') ? 'updated' : 'saved', arg('title'));
      default: {
        let title = arg('title') || arg('id');
        try {
          title = (JSON.parse(part.output ?? '{}') as { title?: string }).title ?? title;
        } catch {
          /* plain text output */
        }
        return title ? `Read the knowledge page “${title}”` : 'Read the knowledge page';
      }
    }
  })();
  return h(
    'button',
    { class: `knowledge-pill${part.isError ? ' error' : ''}${pending ? ' pending' : ''}`, title: 'Open Memories', on: { click: () => openLibrary('memories') } },
    icon('book', 13),
    h('span', {}, label.length > 140 ? `${label.slice(0, 140)}…` : label)
  );
}

export function textOf(parts: Part[]): string {
  return parts
    .map((p) => {
      if (p.kind === 'text') return hidePseudoCalls(p.text);
      // An answer widget copies as the facts it shows, in the person's language.
      const shown = p.kind === 'tool' && isShowCall(p) ? widgetText(p, translate) : null;
      return shown ? (translate(shown) ?? shown) : null;
    })
    .filter((t): t is string => t !== null)
    .join('\n\n');
}
