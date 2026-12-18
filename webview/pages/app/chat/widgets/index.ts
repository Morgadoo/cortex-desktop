/**
 * Answer widgets in the transcript (change `answer-widgets-core`): a `show` call is drawn as its
 * widget, natively, in the answer where the model put it. Nothing the model sent becomes markup:
 * the parameters are read (spec.ts) and drawn with `h` and SVG. A timer's changes are kept with
 * the chat (`chat_widget_state`), and its end is announced by a system notification while the app
 * runs, whichever chat is open.
 */
import type { Part } from '../../core/api';
import { callQuiet } from '../../core/call';
import { translate } from '../../core/i18n';
import { playChime } from '../../core/state';
import { renderChart } from './chart';
import { errorFrame, frame } from './frame';
import { altText, defaultTitle, KIND_ICON, KIND_NAME, readWidget, type Widget } from './spec';

export { isShowCall, showStandsAlone, widgetText } from './spec';
import { renderStat } from './stat';
import { renderClock, renderCountdown, renderTimer, type TimerState, tick, timerAt } from './time';

type ToolPart = Extract<Part, { kind: 'tool' }>;

/** When each widget was first drawn this session, for a live timer whose record is not saved yet. */
const firstSeen = new Map<string, number>();
/** Timer changes made this session, newer than the chat the page last loaded. */
const changedState = new Map<string, TimerState>();
/** Widgets already drawn, so the saved answer that replaces the live one does not enter again. */
const entered = new Set<string>();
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
function setAlarm(callId: string, label: string, seconds: number, shownAt: number, state: TimerState | undefined) {
  const at = timerAt(seconds, shownAt, state, Date.now());
  if (at.running && at.endsAt) {
    const first = !alarms.size;
    alarms.set(callId, { endsAt: at.endsAt, label });
    if (first) watchAlarms();
  } else alarms.delete(callId);
}

function body(w: Widget, part: ToolPart, conversationId: string): Node[] {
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
      const shownAt = part.widget ? Date.parse(part.widget.at) : (firstSeen.get(part.callId) ?? Date.now());
      firstSeen.set(part.callId, shownAt);
      const state = changedState.get(part.callId) ?? (part.widget?.state as TimerState | undefined);
      const label = w.label ?? 'Timer';
      // A timer already over when the chat opens does not ring again.
      if (!alarms.has(part.callId) && timerAt(w.seconds, shownAt, state, Date.now()).running) setAlarm(part.callId, label, w.seconds, shownAt, state);
      return renderTimer(w, {
        shownAt,
        state,
        save: (next) => {
          changedState.set(part.callId, next);
          setAlarm(part.callId, label, w.seconds, shownAt, next);
          void callQuiet('chat_widget_state', { id: conversationId, callId: part.callId, state: next });
        },
      });
    }
  }
}

/** A `show` call as its widget, or as a readable error when it cannot be drawn. */
export function renderWidget(part: ToolPart, conversationId: string): HTMLElement {
  const key = `${conversationId}-${part.callId}`;
  if (part.isError) return errorFrame(String((part.arguments as { kind?: unknown }).kind ?? ''), part.output ?? '', key, false);
  const read = readWidget(part.arguments);
  if (!read.ok) return errorFrame(read.kind, read.reason, key);
  const w = read.widget;
  const own = w.kind === 'chart' || w.kind === 'stat' ? w.title : w.kind === 'timer' || w.kind === 'countdown' ? w.label : undefined;
  const el = frame({ kind: w.kind, icon: KIND_ICON[w.kind], title: own ?? defaultTitle(w), titleIsModel: own !== undefined, alt: altText(w, undefined, translate(KIND_NAME[w.kind]) ?? undefined), body: body(w, part, conversationId), key });
  if (!entered.has(part.callId)) {
    entered.add(part.callId);
    el.classList.add('w-enter');
  }
  return el;
}
