/**
 * The step "Trying the app" (change `watch-the-trial`): live, the copy that is being tried with a
 * drawn pointer and a line that says what is done, and afterwards the list of what was done.
 *
 * The engine makes pictures only for a view that says it is on the screen (`chat_watch_trial`),
 * again every two seconds, and the next one only after the last was drawn. The view patches itself
 * from the event `chat://trial`: the reply around it is not redrawn for each picture.
 *
 * All of its words are translated as they are written (`no-translate`), because names from the
 * page and the model stand among them.
 */
import { listen } from '../../../shared/tauri';
import type { Part } from '../core/api';
import { callQuiet } from '../core/call';
import type { TrialShown } from '../core/generated/ipc';
import { sentence } from '../core/i18n';
import { showAdvanced } from '../core/prefs';
import { announce } from '../ui/a11y';
import { activity } from '../ui/activity';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { elapsed } from '../ui/loader';
import { motion } from '../ui/motion';
import { wasStopped } from './run-report';
import { does, held, kindOf, MOST, opening, type Outcome, outcome, outcomes, type Said, type Step, stepsOf } from './trial-steps';

/** How often a view says that it is there; the engine forgets one after five seconds. */
const BEAT_MS = 2000;
/** The pointer's way to where a movement begins, before it goes to where it ends. */
const GLIDE_MS = 260;

/** A sentence with its names set apart, so each is read in its own direction. */
const shown = (said: Said): (Node | string)[] => sentence(said.text, ...said.slots.map((slot) => h('bdi', {}, slot)));
/** The same as plain text, for a screen reader. */
const spoken = (said: Said): string => sentence(said.text, ...said.slots).join('');

const views = new Set<TrialView>();
let listening = false;
let made = 0;

function hear() {
  if (listening) return;
  listening = true;
  void listen<TrialShown>('chat://trial', (event) => {
    for (const view of views) if (view.shows(event)) view.apply(event);
  });
}

/** The live view of one trial. An empty `call` is the opening before the turn ends. */
export class TrialView {
  readonly el: HTMLElement;
  private readonly id = `${Date.now()}-${made++}`;
  private readonly image = h('img', { alt: '' });
  private readonly pointer = h('div', { class: 'trial-pointer' }, pointerShape());
  private readonly keys = h('div', { class: 'trial-keys', dir: 'ltr' });
  private readonly now = h('div', { class: 'trial-now' });
  private readonly before = h('div', { class: 'trial-before' });
  private readonly stage: HTMLElement;
  private at = 0;
  /** The newest picture given to the image, and the newest one drawn. */
  private pictured = 0;
  private drawn = 0;
  private line = '';
  private placed = '';
  /** The step that landed outside the part that is seen. */
  private away = -1;
  private beat: ReturnType<typeof setInterval> | null = null;

  constructor(
    private readonly chat: string,
    private readonly call: string,
    private readonly steps: readonly Step[]
  ) {
    this.stage = h('div', { class: 'trial-stage waiting', 'aria-hidden': 'true' }, activity('tool', 24), this.image, this.pointer, this.keys);
    this.el = h('div', { class: 'trial no-translate' }, this.stage, this.now, this.before);
    this.pointer.hidden = true;
    this.keys.hidden = true;
    // Its place is kept, so that nothing below moves when it is first said.
    this.before.hidden = !steps.length;
    this.now.append(...sentence('Opening the app'));
    const ready = (well: boolean) => () => {
      if (well) this.stage.classList.remove('waiting');
      this.drawn = this.pictured;
      if (this.beat) this.watch();
    };
    this.image.addEventListener('load', ready(true));
    this.image.addEventListener('error', ready(false));
    // On the screen or not, whatever hides it: a folded step, a chat left, a page scrolled away.
    if (typeof IntersectionObserver === 'undefined') return;
    new IntersectionObserver((entries) => this.look(entries[entries.length - 1]!.isIntersecting)).observe(this.el);
  }

  shows(event: TrialShown): boolean {
    return event.conversationId === this.chat && event.callId === this.call;
  }

  private look(on: boolean) {
    if (on === (this.beat !== null)) return;
    if (!on) {
      clearInterval(this.beat!);
      this.beat = null;
      views.delete(this);
      this.tell(null);
      return;
    }
    hear();
    views.add(this);
    this.beat = setInterval(() => {
      if (!this.el.isConnected) this.look(false);
      else this.watch();
    }, BEAT_MS);
    this.watch();
  }

  private watch() {
    // A window out of sight goes on without pictures, and asks for them when it is back.
    this.tell(document.hidden ? null : this.drawn);
  }

  private tell(have: number | null) {
    void callQuiet<TrialShown | null>('chat_watch_trial', { conversationId: this.chat, callId: this.call, view: this.id, have }).then((now) => now && this.beat && this.apply(now));
  }

  apply(event: TrialShown) {
    if (event.picture && event.pictured > this.pictured) {
      this.pictured = event.pictured;
      this.image.src = `data:image/jpeg;base64,${event.picture}`;
    }
    // An answer and an event may cross on the way.
    if (event.at < this.at) return;
    this.at = event.at;
    this.say(event);
    this.point(event);
  }

  private say(event: TrialShown) {
    const at = event.step ?? event.before?.[0] ?? null;
    const past = event.before && event.before[0] !== at ? event.before : null;
    const over = event.step === null && event.before ? outcome(event.before[1]) : null;
    const line = JSON.stringify([at, over, past, event.away]);
    if (line === this.line || at === null) return;
    this.line = line;
    const step = this.steps[at] ?? {};
    const number = String(at + 1);
    if (event.away && event.step !== null) this.away = event.step;
    const apart = (n: number) => (n === this.away ? [AWAY] : []);
    const says = [...apart(at), ...(over?.says ?? [])];
    const heard = this.now.dataset.step;
    this.now.replaceChildren(h('span', {}, ...sentence('Step {0} of {1}: {2}', number, String(event.of), h('span', {}, ...shown(does(step))))), ...result(says, over?.ok ?? true));
    this.now.dataset.step = number;
    // Heard: each step once, with the one before when it failed, and the last one's failure.
    if (over && !over.ok && at === event.of - 1) announce(over.says.map(spoken).join('. '));
    if (heard !== number) {
      const failed = past && outcome(past[1]);
      const first = failed && !failed.ok ? failed.says.map((said) => `${spoken(said)}. `) : [];
      announce([...first, sentence('Step {0} of {1}: {2}', number, String(event.of), spoken(does(step))).join('')].join(''));
    }
    if (!past) return;
    const how = outcome(past[1]);
    this.before.replaceChildren(h('span', {}, ...sentence('Step {0}: {1}', String(past[0] + 1), h('span', {}, ...shown(does(this.steps[past[0]] ?? {}))))), ...result([...apart(past[0]), ...(how?.says ?? [])], how?.ok ?? true));
  }

  private point(event: TrialShown) {
    const step = event.step === null ? null : (this.steps[event.step] ?? {});
    const key = step && held(step);
    this.keys.hidden = !key;
    if (key) this.keys.replaceChildren(h('kbd', {}, key.key), key.seconds ? h('span', {}, `${key.seconds} s`) : '');
    // It stays where it was, as a hand would leave it, unless that would say something untrue.
    if (step && (event.away || kindOf(step) === 'run')) this.pointer.hidden = true;
    if (!step || !event.lands) return;
    const placed = [event.step, event.lands].join(':');
    if (placed === this.placed) return;
    this.placed = placed;
    const { lands, to } = event;
    const go = ([x, y]: [number, number]) => {
      this.pointer.style.setProperty('left', `${x * 100}%`);
      this.pointer.style.setProperty('top', `${y * 100}%`);
    };
    // The mark begins again with each click, the pointer does not.
    this.pointer.replaceChildren(...(to ? [] : [h('span', { class: 'trial-mark' })]), pointerShape());
    this.pointer.hidden = false;
    if (!to) return go(lands);
    if (motion() !== 'full') return go(to);
    go(lands);
    setTimeout(() => this.placed === placed && go(to), GLIDE_MS);
  }
}

const AWAY: Said = { text: 'It is outside the part of the app that is seen here', slots: [] };

const SVG = 'http://www.w3.org/2000/svg';

/** An arrow with its tip at the top left corner. */
function pointerShape(): SVGSVGElement {
  const svg = document.createElementNS(SVG, 'svg');
  svg.setAttribute('viewBox', '0 0 24 24');
  const path = document.createElementNS(SVG, 'path');
  path.setAttribute('d', 'M1 1v17.5l4.6-4.3 3 7 3.4-1.5-3-6.8h6.3z');
  svg.append(path);
  return svg;
}

/** What follows a step: how it went, and what the app did besides. */
function result(says: Said[], ok: boolean): (HTMLElement | string)[] {
  return says.map((said) => h('span', { class: `trial-went${ok ? '' : ' failed'}` }, ...shown(said)));
}

function row(what: Said, how: Outcome | null | undefined, code?: string): HTMLElement {
  const mark = !how ? h('span', { class: 'trial-dot' }) : icon(how.ok ? 'check' : 'close', 14);
  return h(
    'li',
    { class: how && !how.ok ? 'failed' : '' },
    h('span', { class: 'trial-icon', 'aria-hidden': 'true' }, mark),
    h('div', {}, h('span', {}, ...shown(what)), how && !how.ok ? h('span', { class: 'step-badge' }, ...sentence('Failed')) : null, ...(how ? result(how.says, how.ok) : []), code ? h('pre', { class: 'step-pre' }, code) : null)
  );
}

/** What was done in a trial that is over, and how each step went where the result says it. */
function done(steps: Step[], output: string | null): HTMLElement | null {
  if (!steps.length) {
    const how = opening(output);
    return how ? h('ol', { class: 'trial-steps no-translate' }, row({ text: 'Open the app', slots: [] }, how)) : null;
  }
  const how = outcomes(steps, output);
  const code = (step: Step) => (showAdvanced.get() && typeof step.run === 'string' ? step.run : undefined);
  const left = steps.length - MOST;
  return h(
    'ol',
    { class: 'trial-steps no-translate' },
    steps.slice(0, MOST).map((step, n) => row(does(step), how[n], code(step))),
    left > 0 ? h('li', { class: 'trial-left' }, ...sentence('Steps not made, because one trial makes {0}: {1}', String(MOST), String(left))) : null
  );
}

/** The count beside a trial that runs, which goes on by itself: its view is not redrawn each second. */
export const trialTime = (took: number | undefined) => elapsed(Date.now() - (took ?? 0), 1000);

/** What stands under the step of a call that tries an app: live while it runs, the list after. */
export function renderTrial(part: Extract<Part, { kind: 'tool' }>, running: boolean, chat: string): HTMLElement | null {
  // Refused before it opened anything: its error says why, and no step was made.
  if (part.isError && !wasStopped(part)) return null;
  const steps = stepsOf(part.arguments.try);
  return running ? new TrialView(chat, part.callId, steps).el : done(steps, part.output);
}

/** The opening of an app before a turn ends, which is no call of the model. */
export function renderOpening(chat: string): HTMLElement {
  return new TrialView(chat, '', []).el;
}
