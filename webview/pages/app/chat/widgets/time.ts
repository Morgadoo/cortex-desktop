/**
 * The widgets that tell time: a timer that runs in the answer, a clock for one or more time zones,
 * and a countdown to a date. One ticker drives every widget on screen (once a second, and only
 * while some widget is on screen), so a page full of them still wakes once. The arithmetic is
 * plain functions the tests check.
 */
import { h } from '../../ui/h';
import { icon } from '../../ui/icons';
import { action } from './frame';
import { type Clock, type Countdown, clockFace, countdownTarget, leftText, type Timer, timeLeft, zoneName } from './spec';

/** What the person did to a timer, as `widgets::TimerState` keeps it. */
export type TimerState = { status: 'running'; endsAt: string } | { status: 'paused'; leftMs: number };

export interface TimerNow {
  leftMs: number;
  running: boolean;
  done: boolean;
  /** When it ends (running) or ended, in ms. */
  endsAt: number | null;
}

/** Where a timer is at `now`: shown at `shownAt` for `seconds`, then paused or moved by the person. */
export function timerAt(seconds: number, shownAt: number, state: TimerState | undefined, now: number): TimerNow {
  if (state?.status === 'paused') return { leftMs: Math.max(0, state.leftMs), running: false, done: state.leftMs <= 0, endsAt: null };
  const endsAt = state?.status === 'running' ? Date.parse(state.endsAt) : shownAt + seconds * 1000;
  const leftMs = Math.max(0, endsAt - now);
  return { leftMs, running: leftMs > 0, done: leftMs <= 0, endsAt };
}

/** The state after a button: pause, resume, a minute more, or from the start. */
export function timerAfter(press: 'pause' | 'resume' | 'minute' | 'restart', seconds: number, at: TimerNow, now: number): TimerState {
  switch (press) {
    case 'pause':
      return { status: 'paused', leftMs: at.leftMs };
    case 'resume':
      return { status: 'running', endsAt: new Date(now + at.leftMs).toISOString() };
    case 'minute':
      return at.running ? { status: 'running', endsAt: new Date(now + at.leftMs + 60_000).toISOString() } : { status: 'paused', leftMs: at.leftMs + 60_000 };
    case 'restart':
      return { status: 'running', endsAt: new Date(now + seconds * 1000).toISOString() };
  }
}

/** Every widget's redraw, while it is on screen. */
const ticking = new Set<() => boolean>();
let ticker: ReturnType<typeof setInterval> | null = null;

/** Redraws `draw` each second until it returns false (its widget left the page). */
export function tick(draw: () => boolean) {
  ticking.add(draw);
  ticker ??= setInterval(() => {
    for (const d of ticking) if (!d()) ticking.delete(d);
    if (!ticking.size && ticker) {
      clearInterval(ticker);
      ticker = null;
    }
  }, 1000);
}

const timeOfDay = (ms: number) => new Date(ms).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
/** The ring's circumference, for its dash. */
const RING = 2 * Math.PI * 36;

export interface TimerContext {
  /** When the widget was shown, in ms. */
  shownAt: number;
  state: TimerState | undefined;
  /** Keeps what the person did, so it comes back as they left it. */
  save: (state: TimerState) => void;
}

/** The timer's body: the ring and its time, what it is for, and its buttons. */
export function renderTimer(w: Timer, ctx: TimerContext): Node[] {
  let state = ctx.state;
  const value = document.createElementNS('http://www.w3.org/2000/svg', 'circle');
  for (const [k, v] of Object.entries({ cx: 42, cy: 42, r: 36, class: 'w-ring-value', 'stroke-dasharray': RING.toFixed(1) })) value.setAttribute(k, String(v));
  const track = document.createElementNS('http://www.w3.org/2000/svg', 'circle');
  for (const [k, v] of Object.entries({ cx: 42, cy: 42, r: 36, class: 'w-ring-track' })) track.setAttribute(k, String(v));
  const ring = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  ring.setAttribute('viewBox', '0 0 84 84');
  ring.setAttribute('aria-hidden', 'true');
  ring.append(track, value);
  const face = h('span', { class: 'w-face' });
  const note = h('div', { class: 'w-timer-note' });
  // Said once when it ends, not every second.
  const live = h('div', { class: 'sr-only', 'aria-live': 'polite' });
  const buttons = h('div', { class: 'w-actions' });
  const press = (what: 'pause' | 'resume' | 'minute' | 'restart') => () => {
    const now = Date.now();
    state = timerAfter(what, w.seconds, timerAt(w.seconds, ctx.shownAt, state, now), now);
    ctx.save(state);
    draw();
  };
  let wasDone: boolean | null = null;
  let shownButtons = '';
  const draw = () => {
    const now = Date.now();
    const at = timerAt(w.seconds, ctx.shownAt, state, now);
    face.textContent = clockFace(at.leftMs);
    value.setAttribute('stroke-dashoffset', (RING * (1 - at.leftMs / (w.seconds * 1000 || 1))).toFixed(1));
    face.parentElement?.parentElement?.classList.toggle('done', at.done);
    note.textContent = at.done ? `Ended at ${timeOfDay(at.endsAt ?? now)}` : at.running ? `Ends at ${timeOfDay(at.endsAt!)}` : 'Paused';
    if (wasDone === false && at.done) live.textContent = 'Time is up';
    wasDone = at.done;
    const which = at.done ? 'done' : at.running ? 'running' : 'paused';
    if (which !== shownButtons) {
      shownButtons = which;
      buttons.replaceChildren(
        ...(at.done ? [] : [at.running ? action('Pause', 'pause', press('pause')) : action('Resume', 'play', press('resume'), true), action('+1 min', 'plus', press('minute'))]),
        action('Restart', 'reset', press('restart'))
      );
    }
  };
  const body = [h('div', { class: 'w-timer' }, h('div', { class: 'w-ring' }, ring, face), h('div', { class: 'w-timer-side' }, note, buttons)), live];
  draw();
  tick(() => (face.isConnected ? (draw(), true) : false));
  return body;
}

/** A zone's time and how far its day is from here: "09:30", "tomorrow". */
export function zoneTime(zone: string, now: number): { time: string; day: number } {
  const time = new Date(now).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', timeZone: zone });
  const ymd = (z?: string) => new Intl.DateTimeFormat('en-CA', { year: 'numeric', month: '2-digit', day: '2-digit', ...(z ? { timeZone: z } : {}) }).format(now);
  const day = Math.round((Date.parse(ymd(zone)) - Date.parse(ymd())) / 86_400_000);
  return { time, day };
}

/** The clock's body: the local time, or one row per zone. */
export function renderClock(w: Clock): Node[] {
  const box = h('div', { class: w.zones.length ? 'w-zones' : 'w-local' });
  const draw = () => {
    const now = Date.now();
    if (!w.zones.length) {
      box.replaceChildren(
        h('div', { class: 'w-big' }, new Date(now).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })),
        h('div', { class: 'w-sub' }, new Date(now).toLocaleDateString([], { weekday: 'long', day: 'numeric', month: 'long' }))
      );
      return;
    }
    box.replaceChildren(
      ...w.zones.map((zone) => {
        const { time, day } = zoneTime(zone, now);
        return h(
          'div',
          { class: 'w-zone' },
          h('span', { class: 'w-zone-name no-translate' }, zoneName(zone)),
          h('span', { class: 'w-zone-day' }, day > 0 ? 'Tomorrow' : day < 0 ? 'Yesterday' : ''),
          h('span', { class: 'w-zone-time' }, time)
        );
      })
    );
  };
  draw();
  let minute = new Date().getMinutes();
  tick(() => {
    if (!box.isConnected) return false;
    if (new Date().getMinutes() !== minute) {
      minute = new Date().getMinutes();
      draw();
    }
    return true;
  });
  return [box];
}

/** The countdown's body: the days (or hours) left, and the date. */
export function renderCountdown(w: Countdown): Node[] {
  const target = countdownTarget(w.to) ?? Date.now();
  const big = h('div', { class: 'w-big' });
  const sub = h('div', { class: 'w-sub' });
  const draw = () => {
    const now = Date.now();
    const left = timeLeft(target, now);
    big.textContent = left.days ? String(left.days) : `${left.hours}:${String(left.minutes).padStart(2, '0')}`;
    sub.textContent = leftText(target, now);
  };
  draw();
  let minute = new Date().getMinutes();
  tick(() => {
    if (!big.isConnected) return false;
    if (new Date().getMinutes() !== minute) {
      minute = new Date().getMinutes();
      draw();
    }
    return true;
  });
  const when = new Date(target).toLocaleString([], { weekday: 'short', day: 'numeric', month: 'long', year: 'numeric', ...(w.to.length > 10 ? { hour: '2-digit', minute: '2-digit' } : {}) });
  return [h('div', { class: 'w-countdown' }, h('div', {}, big, sub), h('div', { class: 'w-when' }, icon('calendar', 14), h('span', {}, when)))];
}
