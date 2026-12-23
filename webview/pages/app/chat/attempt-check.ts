/**
 * The result of a task's tests, at the top of its Changes (change `attempt-check`): what was run
 * by the app, over which files, and what that says of the changes below. Only a pass over the
 * files as they are, with the tests untouched, reads as a success; the wording never says whose
 * fault a failure is, because the check has nothing older to compare it with.
 */
import { call, invoke } from '../core/call';
import type { AttemptCheck, TaskCheck } from '../core/generated/ipc';
import { sentence } from '../core/i18n';
import { plural } from '../core/plural';
import { h } from '../ui/h';
import { elapsedText } from '../ui/loader';
import { badge, button } from '../ui/ui';
import { dateTime } from '../core/locale';

export interface CheckWords {
  badge: string;
  tone: 'neutral' | 'success' | 'warning' | 'danger';
  text: string;
}

const words = (label: string, tone: CheckWords['tone'], text: string): CheckWords => ({ badge: label, tone, text });

function ofResult(check: AttemptCheck): CheckWords {
  switch (check.outcome) {
    case 'passed':
      if (check.judgingTotal) return words('Look first', 'warning', 'The tests passed, but the tests or their settings changed too. Look at those files first.');
      return words('Passed', 'success', check.corrected ? "The project's tests passed on these files after one correction." : "The project's tests passed on these files.");
    case 'failed':
      return words('Failed', 'danger', check.corrected ? "The project's tests are still failing after one correction." : "The project's tests are failing.");
    case 'timedOut':
      return words('Not finished', 'warning', 'The tests took too long and were stopped.');
    case 'filesMoved':
      return words('Not finished', 'warning', 'Files changed while the tests ran, so the result does not count.');
    case 'noSandbox':
      return words('Not checked', 'neutral', 'The tests did not run: this computer cannot isolate them.');
    case 'notAllowed':
      return words('Not checked', 'neutral', 'The tests did not run because they were not allowed.');
    case 'notFound':
      return words('Not checked', 'neutral', 'The tests did not run: a program or package they need is not available.');
    case 'error':
      return words('Not checked', 'neutral', 'The tests could not start.');
  }
}

/** How a task's check reads. A result about other files is out of date, whatever it was. */
export function checkWords(check: TaskCheck): CheckWords {
  if (!check.command) return words('Not checked', 'neutral', 'No check is set up for this project.');
  if (!check.result) return words('Not checked', 'neutral', 'These changes have not been checked.');
  if (!check.current) return words('Out of date', 'warning', 'Files changed after this check. It does not cover the changes below.');
  return ofResult(check.result);
}

/**
 * Why nothing will bring this check up to date: the app checks its own assistant's work, never an
 * external agent's, so it promises no run there.
 */
export function notChecking(check: TaskCheck, external: boolean): string | null {
  return external && !(check.result && check.current) ? "An external agent works on this task, so the app does not run the project's tests." : null;
}

/** Whether the details open by themselves: a failure is there to be looked into. */
export const opensDetails = (check: TaskCheck): boolean => check.current && check.result?.outcome === 'failed';

/** What the check printed, read when asked for and never translated. */
function output(taskId: string): HTMLElement {
  const place = h('div', { class: 'attempt-check-output', role: 'status' });
  const show = button({ size: 'sm', label: 'Show output' });
  show.addEventListener('click', async () => {
    show.disabled = true;
    try {
      const text = await invoke<string>('chat_task_check_output', { taskId });
      const printed = h('pre', { class: 'no-translate', dir: 'ltr', tabindex: '0', 'aria-label': 'Output' }, text.trim() || '—');
      place.replaceChildren(printed);
      printed.focus();
    } catch {
      place.replaceChildren(h('p', { class: 'muted' }, 'This output is no longer kept.'));
    }
  });
  place.append(show);
  return place;
}

function details(taskId: string, check: AttemptCheck, open: boolean): HTMLElement {
  const more = check.judgingTotal - check.judging.length;
  return h(
    'details',
    { open },
    h('summary', {}, 'Details'),
    check.outcome === 'failed' ? h('p', {}, 'This check cannot tell old failures from new ones. These tests may have been failing before this task.') : null,
    h(
      'p',
      { class: 'attempt-check-facts muted' },
      h('time', { class: 'no-translate', datetime: check.at }, dateTime(check.at)),
      h('span', {}, sentence('Ran for {0}', elapsedText(check.seconds * 1000))),
      check.exitCode === null ? null : h('span', {}, sentence('Exit code {0}', String(check.exitCode)))
    ),
    check.judgingTotal
      ? [
          h('p', {}, 'Tests or test settings changed in this task:'),
          h(
            'ul',
            { class: 'no-translate' },
            check.judging.map((path) => h('li', {}, h('bdi', { dir: 'ltr' }, path)))
          ),
          more > 0 ? h('p', {}, plural(more, { one: 'and {0} more file', other: 'and {0} more files' })) : null,
        ]
      : null,
    check.output ? output(taskId) : null
  );
}

/**
 * The usual test command of the project, for the person to choose: nothing runs before that. A
 * refusal means the project's files changed, so `reload` brings the command they suggest now.
 */
function suggestion(taskId: string, command: string, used: () => void, reload: () => void): HTMLElement {
  const use = button({ size: 'sm', label: 'Use this check' });
  use.addEventListener('click', () => {
    use.disabled = true;
    call('chat_task_check_use', { taskId, command })
      .then(used)
      .catch(() => reload());
  });
  return h('div', { class: 'attempt-check-offer' }, h('p', {}, sentence('The app can run {0} by itself after each change, in this task and the next ones of this project.', h('code', { dir: 'ltr' }, command))), use);
}

/** The section for a task's check, `external` when another agent program runs the task; `reload` reads the changes again. */
export function checkSection(taskId: string, check: TaskCheck, external: boolean, reload: () => void): HTMLElement {
  const said = checkWords(check);
  const why = notChecking(check, external);
  const section = h(
    'section',
    { class: 'attempt-check', 'aria-label': "The project's tests", tabindex: '-1' },
    h('div', { class: 'attempt-check-head' }, h('strong', {}, "Check: the project's tests pass"), badge(said.badge, said.tone), check.command ? h('code', { dir: 'ltr', title: 'Test command' }, check.command) : null),
    h('p', {}, said.text)
  );
  if (why) section.append(h('p', {}, why));
  else if (check.suggestion) {
    const command = check.suggestion;
    section.append(
      suggestion(
        taskId,
        command,
        () => {
          const next = checkSection(taskId, { ...check, command, suggestion: null }, external, reload);
          section.replaceWith(next);
          next.focus();
        },
        reload
      )
    );
  } else if (!check.command) section.append(h('details', {}, h('summary', {}, 'Details'), h('p', {}, 'To add one, put a "test" command in the cortex.json file of the project.')));
  if (check.result) section.append(details(taskId, check.result, opensDetails(check)));
  return section;
}
