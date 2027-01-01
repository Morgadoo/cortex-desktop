/**
 * What the assistant does while it tries an app (change `watch-the-trial`), in words: each step of
 * a `canvas` call's `try`, and how it went as the call's result says it
 * (`canvas/trial.rs`, `report`). A chat keeps both, so a chat saved before this shows them too.
 *
 * No DOM here: the tests import it.
 */
import { formatNumber } from '../core/locale';

/** A sentence of the app's with what the page or the model wrote in its slots, which is never translated. */
export interface Said {
  text: string;
  slots: string[];
}

export type Step = Record<string, unknown>;

/** Steps one trial makes at most (`MAX_STEPS` in trial.rs). */
export const MOST = 30;
/** Longest a key is held, in seconds (`HELD` in trial/webkit.rs). */
const HELD = 8;
/** Of a name or a text, in a line. */
const LONG = 60;

const say = (text: string, ...slots: string[]): Said => ({ text, slots });
const short = (value: unknown, most = LONG): string => {
  const text = String(value ?? '')
    .replace(/\s+/g, ' ')
    .trim();
  const letters = [...text];
  return letters.length > most ? `${letters.slice(0, most).join('').trimEnd()}…` : text;
};

/** The steps of a call's `try`, read as the engine reads them (`steps_of`); none when they cannot be. */
export function stepsOf(value: unknown): Step[] {
  let steps = value;
  if (typeof value === 'string' && value.trim()) {
    try {
      steps = JSON.parse(value);
    } catch {
      return [];
    }
  }
  const isStep = (step: unknown): step is Step => typeof step === 'object' && step !== null && !Array.isArray(step);
  // A step that also waits is two.
  const whole = ({ wait, ...step }: Step) => (wait != null && kindOf(step) ? [step, { wait }] : [{ ...step, ...(wait != null && { wait }) }]);
  if (Array.isArray(steps)) return steps.every(isStep) ? steps.flatMap(whole) : [];
  return isStep(steps) && Object.keys(steps).length > 0 ? whole(steps) : [];
}

/** What a step is made with, in the order the trial looks for it (`trial/probe.js`). */
const KINDS = ['run', 'click', 'keys', 'key', 'wait', 'type', 'press', 'move'] as const;

export function kindOf(step: Step): (typeof KINDS)[number] | null {
  return KINDS.find((kind) => step[kind] !== undefined && step[kind] !== null) ?? null;
}

const ARROWS: Record<string, string> = { arrowleft: '←', arrowright: '→', arrowup: '↑', arrowdown: '↓' };
const SAME: Record<string, string> = { ' ': 'Space', spacebar: 'Space', esc: 'Escape', return: 'Enter', ctrl: 'Control' };

/** A key as it is written on a keyboard: `KeyW` is W. */
function keyName(name: unknown): string {
  const plain = String(name ?? '').replace(/^(?:key|digit)(?=.$)|(?<=^(?:shift|control|alt|meta))(?:left|right)$/gi, '');
  const known = ARROWS[plain.toLowerCase()] ?? SAME[plain.toLowerCase()];
  return known ?? short(plain.charAt(0).toUpperCase() + plain.slice(1), 20);
}

/** How long a step lasts, when it says so. */
function lasts(value: unknown): string {
  const seconds = Math.min(HELD, Number(value) || 0);
  return seconds > 0 ? formatNumber(seconds, 1) : '';
}

/** The mouse button of a press, or null when it is a key. */
function button(step: Step): 'left' | 'right' | null {
  const name = String(step.press).toLowerCase();
  return name === 'left' || name === 'right' ? name : null;
}

/** What a step holds down, and for how long: written on the picture. */
export function held(step: Step): { key: string; seconds: string } | null {
  const kind = kindOf(step);
  if (kind === 'keys') {
    const names = Array.isArray(step.keys) ? step.keys : [step.keys];
    return { key: names.slice(0, 5).map(keyName).join(' + '), seconds: lasts(step.seconds) };
  }
  if (kind !== 'key' && !(kind === 'press' && !button(step))) return null;
  return { key: keyName(step[kind]), seconds: lasts(step.seconds) };
}

/** What a step does, as a line says it. */
export function does(step: Step): Said {
  const kind = kindOf(step);
  const key = held(step);
  if (key) return key.seconds ? say('Hold {0} for {1} s', key.key, key.seconds) : say('Press {0}', key.key);
  switch (kind) {
    case 'click':
      return say('Click “{0}”', short(step.click));
    case 'wait': {
      const seconds = lasts(step.wait);
      return seconds ? say('Wait {0} s', seconds) : say('Wait a moment');
    }
    case 'type':
      return step.into ? say('Write “{0}” in “{1}”', short(step.type), short(step.into)) : say('Write “{0}”', short(step.type));
    case 'press': {
      const seconds = lasts(step.seconds);
      if (button(step) === 'right') return seconds ? say('Hold the right mouse button for {0} s', seconds) : say('Press the right mouse button');
      return seconds ? say('Hold the left mouse button for {0} s', seconds) : say('Press the left mouse button');
    }
    case 'move':
      return say('Move the mouse');
    // Nothing of it is seen, and a value that was set could be taken for one that was reached.
    case 'run':
      return say('Read or change a value in the app');
    default:
      return say('Do something in the app');
  }
}

/** How a step went. */
export interface Outcome {
  ok: boolean;
  says: Said[];
}

/** A JSON string at the start of `text`. */
function quoted(text: string): string | null {
  const found = text.match(/^"(?:[^"\\]|\\.)*"/)?.[0];
  if (!found) return null;
  try {
    return JSON.parse(found) as string;
  } catch {
    return null;
  }
}

/** What the app gave or asked for during a step, which its line ends with (`files` in trial.rs). */
function extras(rest: string): Said[] {
  const out: Said[] = [];
  for (const [, how, name] of rest.matchAll(/; the app (gave|offered) the file ("(?:[^"\\]|\\.)*")/g)) {
    const file = short(quoted(name!) ?? '');
    out.push(how === 'gave' ? say('The app gave the file “{0}”', file) : say('The app offered the file “{0}”, which was refused', file));
  }
  if (rest.includes('; the user is asked to print,')) out.push(say('The app asked to print'));
  if (rest.includes('; the user is asked to choose a file,')) out.push(say('The app asked for a file'));
  return out;
}

/** How a step went, from the words of the report (`went` in trial.rs); null when they are not its own. */
export function outcome(went: string): Outcome | null {
  if (went.startsWith('failed: ')) {
    const why = went.slice('failed: '.length);
    const name = why.match(/^nothing on the page is called "(.*?)"(?:$|; )/)?.[1];
    if (name !== undefined) return { ok: false, says: [say('Nothing on the page is called “{0}”', name)] };
    if (why.startsWith('the app has the mouse captured')) return { ok: false, says: [say('The app holds the mouse, so nothing can be clicked')] };
    if (why.startsWith('there is no field to write in')) return { ok: false, says: [say('There is no field to write in')] };
    if (why.startsWith('the click was lost')) return { ok: false, says: [say('The click was lost: the app drew the button again while it was pressed')] };
    if (why.startsWith('the field lost the focus')) return { ok: false, says: [say('The field stopped taking letters while the text was written')] };
    if (/^\S.* is drawn over "/.test(why)) return { ok: false, says: [say('Something is drawn over it, so it cannot be clicked')] };
    return { ok: false, says: [say('{0}', short(why, 300))] };
  }
  if (went.startsWith('no answer')) return { ok: false, says: [say('The app did not answer')] };
  // What a `run` step read says nothing without its code: both are advanced details.
  if (went.startsWith('gave ')) return { ok: true, says: [say('Done')] };
  const came = went.match(/^done, and this came onto the page: ("(?:[^"\\]|\\.)*")(.*)$/);
  if (came) {
    const words = quoted(came[1]!);
    return words === null ? null : { ok: true, says: [say('Done, and this came onto the page: “{0}”', short(words, 200)), ...extras(came[2]!)] };
  }
  const found = went.match(/^done(, and nothing in the picture changed|, and the picture hardly changed \([\d.]+ %\)|; \d+ % of the picture changed)?(?=$|; )/);
  if (!found) return null;
  const more = extras(went.slice(found[0].length));
  const how = found[1];
  if (!how) return { ok: true, says: [say('Done'), ...more] };
  if (how.includes('nothing')) return { ok: true, says: [say('Done, and nothing in the picture changed'), ...more] };
  if (how.includes('hardly')) return { ok: true, says: [say('Done, and the picture hardly changed'), ...more] };
  return { ok: true, says: [say('Done, and the picture changed'), ...more] };
}

/** JSON with sorted keys, as the engine writes a step. */
function stable(value: unknown): string {
  if (typeof value !== 'object' || value === null) return JSON.stringify(value) ?? 'null';
  if (Array.isArray(value)) return `[${value.map(stable).join(',')}]`;
  const entries = Object.entries(value).sort(([a], [b]) => (a < b ? -1 : 1));
  return `{${entries.map(([key, item]) => [JSON.stringify(key), stable(item)].join(':')).join(',')}}`;
}

/** What a line of the report says after the step itself, or null when it is about another step. */
function after(rest: string, step: Step): string | null {
  const own = stable(step);
  for (let end = rest.indexOf('}: '); end >= 0; end = rest.indexOf('}: ', end + 1)) {
    try {
      if (stable(JSON.parse(rest.slice(0, end + 1))) === own) return rest.slice(end + 3);
    } catch {
      // Not the end of the step yet.
    }
  }
  // A long step is cut there at 120 characters.
  const cut = [...rest].slice(0, 120).join('');
  return own.startsWith(cut) && rest.startsWith(': ', cut.length) ? rest.slice(cut.length + 2) : null;
}

/**
 * How each step went, from the call's saved result, which has one line for each with the step in
 * it. A line that is there twice, as when a program's error spreads over lines and looks like one,
 * or that is about another step is not trusted: then nothing is said of how that step went.
 */
export function outcomes(steps: readonly Step[], output: string | null): (Outcome | null)[] {
  const lines = new Map<number, string[]>();
  for (const [, n, rest] of (output ?? '').matchAll(/^Step (\d+): (.*)$/gm)) lines.set(Number(n), [...(lines.get(Number(n)) ?? []), rest!]);
  return steps.slice(0, MOST).map((step, n) => {
    const own = lines.get(n + 1) ?? [];
    const went = own.length === 1 ? after(own[0]!, step) : null;
    return went === null ? null : outcome(went);
  });
}

/** How an app opened, for a trial without steps; null when the result is no report. */
export function opening(output: string | null): Outcome | null {
  const lines = (output ?? '').split('\n');
  if (!lines[0]?.startsWith('The app was opened out of sight')) return null;
  if (lines.some((line) => line.startsWith('It stopped answering, and was closed'))) return { ok: false, says: [say('The app stopped answering')] };
  if (lines.some((line) => line.startsWith('Error: '))) return { ok: false, says: [say('It opened with errors')] };
  if (lines.some((line) => line.startsWith('The page is blank'))) return { ok: false, says: [say('The page is blank')] };
  return lines.includes('No errors.') ? { ok: true, says: [say('It opened without errors')] } : null;
}
