/**
 * Answer widgets in the transcript (change `answer-widgets-core`): a `show` call is drawn as its
 * widget, natively, in the answer where the model put it. Nothing the model sent becomes markup:
 * the parameters are read (spec.ts) and drawn with `h` and SVG. A timer's changes are kept with
 * the chat (`chat_widget_state`), and its end is announced by a system notification while the app
 * runs, whichever chat is open.
 */
import type { Part } from '../../core/api';
import { callQuiet, invoke, reported, shown } from '../../core/call';
import { h } from '../../ui/h';
import { icon } from '../../ui/icons';
import { translate } from '../../core/i18n';
import { playChime } from '../../core/state';
import { renderChart } from './chart';
import { errorFrame, frame } from './frame';
import { altText, defaultTitle, KIND_ICON, KIND_NAME, readWidget, type Widget } from './spec';

export { isShowCall, showStandsAlone, widgetText } from './spec';
import { renderStat } from './stat';
import { renderClock, renderCountdown, renderTimer, type TimerState, tick, timerAt } from './time';

type ToolPart = Extract<Part, { kind: 'tool' }>;

/** Timer changes made this session, newer than the chat the page last loaded. */
const changedState = new Map<string, TimerState>();
/** Widgets already drawn, so the saved answer that replaces the live one does not enter again. */
const entered = new Map<string, HTMLElement>();
/** Running timers, so their end is announced from any page. */
const alarms = new Map<string, { endsAt: number; label: string }>();

function watchAlarms() {
  tick(() => {
    const now = Date.now();
    for (const [id, alarm] of alarms) {
      if (alarm.endsAt > now) continue;
      alarms.delete(id);
      void callQuiet('chat_notify', { title: alarm.label, body: 'Time is up.' });
      playChime();
    }
    return alarms.size > 0;
  });
}

/** Keeps a timer's alarm in step with its state. */
function setAlarm(key: string, label: string, seconds: number, shownAt: number, state: TimerState | undefined) {
  const at = timerAt(seconds, shownAt, state, Date.now());
  if (at.running && at.endsAt) {
    const first = !alarms.size;
    alarms.set(key, { endsAt: at.endsAt, label });
    if (first) watchAlarms();
  } else alarms.delete(key);
}

function body(w: Widget, part: ToolPart, conversationId: string, key: string, alarmKey: string): Node[] {
  switch (w.kind) {
    case 'chart':
      return renderChart(w);
    case 'stat':
      return renderStat(w);
    case 'clock':
      return renderClock(w);
    case 'countdown':
      return renderCountdown(w);
    case 'timer': {
      const shownAt = Date.parse(part.widget!.at);
      const state = changedState.get(key) ?? (part.widget?.state as TimerState | undefined);
      const label = w.label ?? 'Timer';
      // A timer already over when the chat opens does not ring again.
      setAlarm(alarmKey, label, w.seconds, shownAt, state);
      return renderTimer(w, {
        shownAt,
        state,
        save: (next) => {
          changedState.set(key, next);
          setAlarm(alarmKey, label, w.seconds, shownAt, next);
          void reported(invoke('chat_widget_state', { id: conversationId, callId: part.callId, state: next }), () => 'The timer change could not be saved.').catch(shown);
        },
      });
    }
  }
}

/** A `show` call as its widget, or as a readable error when it cannot be drawn. */
export function renderWidget(part: ToolPart, conversationId: string): HTMLElement {
  const alarmKey = `${conversationId.length}-${conversationId}-${part.callId}`;
  const key = `${alarmKey}-${part.widget?.at ?? ''}`;
  if (part.output === null || part.isError) alarms.delete(alarmKey);
  if (part.output === null) return h('div', { class: 'step-row muted small', role: 'status' }, h('span', { class: 'step-icon spin' }, icon('spinner', 14)), 'Preparing widget…');
  if (part.isError) return errorFrame(String((part.arguments as { kind?: unknown }).kind ?? ''), part.output, key, part.output === 'Stopped');
  const read = readWidget(part.arguments);
  if (!read.ok) return errorFrame(read.kind, read.reason, key);
  const w = read.widget;
  if (w.kind === 'timer' && (!part.widget || !Number.isFinite(Date.parse(part.widget.at)))) return errorFrame(w.kind, 'Widget not shown', key);
  const own = w.kind === 'chart' || w.kind === 'stat' ? w.title : w.kind === 'timer' || w.kind === 'countdown' ? w.label : undefined;
  const el = frame({
    kind: w.kind,
    icon: KIND_ICON[w.kind],
    title: own ?? defaultTitle(w),
    titleIsModel: own !== undefined,
    alt: altText(w, undefined, translate(KIND_NAME[w.kind]) ?? undefined),
    body: body(w, part, conversationId, key, alarmKey),
    key,
  });
  if (!entered.has(key)) el.classList.add('w-enter');
  entered.set(key, el);
  tick(() => {
    // A redraw can replace the live frame with a saved one before the next tick.
    if (entered.get(key) !== el) return false;
    if (el.isConnected) return true;
    entered.delete(key);
    changedState.delete(key);
    return false;
  });
  return el;
}
