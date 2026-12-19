/**
 * Answer widgets (change `answer-widgets-core`): reading a `show` call, the text a screen reader
 * and Copy get, the chart's geometry, the timer's arithmetic, and each kind drawn into a small
 * stand-in DOM: its region, name, description and marks, and the error frame.
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import { byClass, byTag, type FakeElement, installFakeDom } from '../../../../testing/fake-dom';
import type { Part } from '../../core/api';
import { applyEvent, state } from '../../core/state';
import { renderWidget } from './index';
import { barLayout, niceAxis, pieLayout, renderChart, shownLabels } from './chart';
import { errorFrame, frame } from './frame';
import { altText, clockFace, countdownTarget, type Chart, leftText, lengthText, readWidget, showStandsAlone, type Widget, widgetText } from './spec';
import { renderStat, trend } from './stat';
import { renderClock, renderCountdown, renderTimer, timerAfter, timerAt } from './time';

installFakeDom();

const read = (args: unknown): Widget => {
  const r = readWidget(args);
  assert.ok(r.ok, `refused: ${JSON.stringify(args)}`);
  return r.widget;
};
const sales = { kind: 'chart', params: { type: 'bar', title: 'Vendas', labels: ['jan', 'fev', 'mar'], series: [{ name: '2026', values: [10, 14, 9] }], unit: '€' } };
const tool = (args: unknown, extra: Partial<Extract<Part, { kind: 'tool' }>> = {}): Part => ({ kind: 'tool', callId: 'c1', name: 'show', arguments: args as Record<string, unknown>, output: 'Shown.', isError: false, ...extra });

test('only confirmed timers ring, independently across chats, before the answer finishes', async (t) => {
  for (const [target, key] of [
    [globalThis, 'window'],
    [document, 'body'],
    [document, 'querySelector'],
  ] as const) {
    const original = Object.getOwnPropertyDescriptor(target, key);
    t.after(() => {
      if (original) Object.defineProperty(target, key, original);
      else Reflect.deleteProperty(target, key);
    });
  }
  t.after(() => state.live.clear());
  t.mock.timers.enable({ apis: ['Date', 'setInterval'], now: 100_000 });
  const rings: string[] = [];
  const edits: unknown[] = [];
  const invoke = async (command: string, args: { title: string }) => {
    if (command === 'chat_notify') rings.push(args.title);
    if (command === 'chat_widget_state') edits.push(args);
  };
  Object.assign(globalThis, { window: { __TAURI_INTERNALS__: { invoke } } });
  const start = (conversationId: string, callId: string) => {
    applyEvent({ type: 'toolStart', conversationId, callId, name: 'show', arguments: { kind: 'timer', seconds: 3, label: conversationId + callId } });
    const parts = state.live.get(conversationId)!.parts;
    const part = parts[parts.length - 1]!;
    assert.ok(part.kind === 'tool');
    const pending = renderWidget(part, conversationId);
    assert.match(pending.textContent!, /Preparing/);
    assert.equal(byTag(pending, 'button').length, 0);
    assert.equal(widgetText(part), null);
    return (isError = false) => {
      const widget = { callId, at: new Date(Date.now() - 1000).toISOString(), v: 1 };
      applyEvent({ type: 'toolEnd', conversationId, callId, isError, output: isError ? 'Refused' : 'Shown.', ...(isError ? {} : { widget }) });
      return renderWidget(part, conversationId);
    };
  };
  const batch = ['1', '2', '3', '4'].map((id) => start('a', id));
  start('cancelled', '1');
  applyEvent({ type: 'done', conversationId: 'cancelled', cancelled: true });
  const cancelled = state.live.get('cancelled')!.parts[0]!;
  assert.ok(cancelled.kind === 'tool' && cancelled.isError);
  assert.equal(byTag(renderWidget(cancelled, 'cancelled'), 'button').length, 0);
  start('disabled', '1')(true);
  t.mock.timers.tick(5000);
  assert.deepEqual(rings, []);
  const accepted = batch.slice(0, 3).map((end) => end());
  batch[3]!(true);
  for (const el of accepted) assert.ok(byTag(el, 'button').some((b) => b.textContent === 'Pause'));
  const other = start('b', '1')();
  const failed = start('failed', '1');
  failed();
  failed(true);
  assert.ok(other.classList.contains('w-enter'));
  byTag(accepted[0], 'button')
    .find((b) => b.textContent === 'Pause')!
    .fire('click');
  assert.deepEqual(edits, [{ id: 'a', callId: '1', state: { status: 'paused', leftMs: 2000 } }]);
  const first = state.live.get('a')!.parts[0]!;
  assert.ok(first.kind === 'tool');
  const redraw = renderWidget(first, 'a');
  assert.ok(!redraw.classList.contains('w-enter'));
  assert.ok(byTag(redraw, 'button').some((b) => b.textContent === 'Resume'));
  t.mock.timers.tick(2000);
  assert.deepEqual(rings, ['a2', 'a3', 'b1']);
  t.mock.timers.tick(5000);
  assert.equal(rings.length, 3);
  // The fake frames are detached. Reopening should read the record again.
  const reopened = renderWidget(first, 'a');
  assert.ok(reopened.classList.contains('w-enter'));
  assert.ok(!byTag(reopened, 'button').some((b) => b.textContent === 'Resume'));
  const body = document.createElement('div');
  Object.assign(document, { body, querySelector: () => null });
  Object.assign(window, {
    setTimeout: () => 0,
    __TAURI_INTERNALS__: {
      invoke: async () => {
        throw new Error('write failed');
      },
    },
  });
  byTag(accepted[0], 'button')
    .find((b) => b.textContent === 'Resume')!
    .fire('click');
  await Promise.resolve();
  assert.match(body.textContent!, /timer change could not be saved/);
  t.mock.timers.tick(3000);
});

test('a show call is read as the backend reads it, and a bad one says why', () => {
  assert.equal(read(sales).kind, 'chart');
  // Flattened, or params as a JSON string: small models do both.
  assert.deepEqual(read({ kind: 'timer', seconds: 300, label: 'Chá' }), { kind: 'timer', seconds: 300, label: 'Chá' });
  assert.deepEqual(read({ kind: 'timer', params: '{"seconds": 60}' }), { kind: 'timer', seconds: 60, label: undefined });
  assert.deepEqual(read({ kind: 'clock', params: { zones: ['Asia/Tokyo', 'Not/AZone'] } }), { kind: 'clock', zones: ['Asia/Tokyo'] });
  const bad = (args: unknown, why: RegExp) => {
    const r = readWidget(args);
    assert.ok(!r.ok);
    assert.match(r.reason, why);
  };
  bad({ kind: 'chart', params: { type: 'bar', labels: ['a', 'b'], series: [{ values: [1] }] } }, /do not match/);
  bad({ kind: 'chart', params: { type: 'pie', labels: ['a', 'b'], series: [{ values: [1, -1] }] } }, /pie/);
  bad({ kind: 'timer', params: { seconds: 0 } }, /no length/);
  bad({ kind: 'countdown', params: { to: 'soon' } }, /no date/);
  bad({ kind: 'stat', params: { items: [{ label: 'x' }] } }, /no label or value/);
  bad({ kind: 'weather', params: { place: 'Lisboa' } }, /not available/);
});

test('the widget as text carries its facts, for screen readers, Copy and the export', () => {
  assert.equal(altText(read(sales), 'en'), 'Chart Vendas: jan 10 €, fev 14 €, mar 9 €');
  const two = read({
    kind: 'chart',
    params: {
      type: 'line',
      labels: ['S1', 'S2'],
      series: [
        { name: 'Cloud', values: [3, 4.5] },
        { name: 'Local', values: [1, 2] },
      ],
    },
  });
  assert.equal(altText(two, 'en'), 'Chart: Cloud: S1 3, S2 4.5; Local: S1 1, S2 2');
  assert.equal(altText(read({ kind: 'timer', params: { seconds: 5400, label: 'Bolo' } })), 'Timer Bolo: 1 h 30 min');
  assert.equal(altText(read({ kind: 'clock', params: {} })), 'Clock: local time');
  // A heading that already names the kind is not named twice, in English or in the interface's language.
  assert.equal(altText(read({ kind: 'timer', params: { seconds: 300, label: 'Temporizador de 5 minutos' } }), 'pt', 'Temporizador'), 'Temporizador de 5 minutos: 5 min');
  assert.equal(altText(read({ kind: 'chart', params: { type: 'bar', title: 'Sales chart', labels: ['a'], series: [{ values: [1] }] } })), 'Sales chart: a 1');
  assert.equal(altText(read({ kind: 'clock', params: { zones: ['America/New_York'] } })), 'Clock: New York');
  assert.equal(altText(read({ kind: 'stat', params: { title: 'Dezembro', items: [{ label: 'Custo', value: 13.9, unit: '€', delta: -4.5 }] } }), 'en'), 'Dezembro: Custo 13.9 € (−4.5 %)');
  assert.match(altText(read({ kind: 'countdown', params: { to: '2026-12-25', label: 'Natal' } }), 'en'), /^Countdown Natal: December 25, 2026$/);
  // Copy reads a drawn widget, never a refused call.
  assert.equal(widgetText(tool(sales) as Extract<Part, { kind: 'tool' }>), 'Chart Vendas: jan 10 €, fev 14 €, mar 9 €');
  assert.equal(widgetText(tool(sales, { isError: true }) as Extract<Part, { kind: 'tool' }>), null);
});

test('a refused show call stands in the answer only when nothing replaced it', () => {
  const refused = tool({ kind: 'chart' }, { isError: true, output: 'Invalid params' });
  assert.equal(showStandsAlone([refused], 0), true);
  assert.equal(showStandsAlone([refused, tool(sales)], 0), false);
  assert.equal(showStandsAlone([refused, tool(sales)], 1), true);
  assert.equal(showStandsAlone([{ kind: 'text', text: 'x' }], 0), false);
});

test('the value axis is round and includes zero; bars stand on it', () => {
  assert.deepEqual(niceAxis([10, 14, 9]), { min: 0, max: 15, ticks: [0, 5, 10, 15] });
  assert.deepEqual(niceAxis([-3, 8]).ticks, [-5, 0, 5, 10]);
  assert.deepEqual(niceAxis([0, 0]).ticks.slice(0, 2), [0, 0.25]);
  const chart = read(sales) as Chart;
  const axis = niceAxis([10, 14, 9]);
  const bars = barLayout(chart, axis);
  assert.equal(bars.length, 3);
  const bottoms = bars.map((b) => Math.round(b.y + b.height));
  assert.ok(
    bottoms.every((y) => y === bottoms[0]),
    'one baseline'
  );
  assert.ok(bars[1]!.height > bars[0]!.height && bars[0]!.height > bars[2]!.height, '14 > 10 > 9');
  assert.deepEqual(shownLabels(30).length, 10);
  const slices = pieLayout([1, 1, 2]);
  assert.deepEqual(
    slices.map((s) => s.share),
    [0.25, 0.25, 0.5]
  );
  assert.ok(slices.every((s) => s.path.startsWith('M ')));
});

test('a timer counts from when it was shown, pauses, takes a minute more and restarts', () => {
  const shown = Date.parse('2026-12-18T10:00:00Z');
  const at = (state: Parameters<typeof timerAt>[2], now: number) => timerAt(300, shown, state, now);
  assert.deepEqual(at(undefined, shown + 60_000), { leftMs: 240_000, running: true, done: false, endsAt: shown + 300_000 });
  assert.equal(at(undefined, shown + 400_000).done, true);
  const paused = timerAfter('pause', 300, at(undefined, shown + 60_000), shown + 60_000);
  assert.deepEqual(paused, { status: 'paused', leftMs: 240_000 });
  assert.equal(at(paused, shown + 999_000).leftMs, 240_000, 'a paused timer waits');
  const more = timerAfter('minute', 300, at(paused, shown + 70_000), shown + 70_000);
  assert.deepEqual(more, { status: 'paused', leftMs: 300_000 });
  const resumed = timerAfter('resume', 300, at(more, shown + 80_000), shown + 80_000);
  assert.equal(at(resumed, shown + 80_000).endsAt, shown + 380_000);
  assert.equal(at(timerAfter('restart', 300, at(undefined, shown + 400_000), shown + 400_000), shown + 400_000).leftMs, 300_000);
  assert.equal(clockFace(299_100), '5:00');
  assert.equal(clockFace(3_725_000), '1:02:05');
  assert.equal(lengthText(45), '45 s');
});

test('a countdown reads local dates and says what is left', () => {
  assert.equal(countdownTarget('2026-12-25'), new Date(2026, 11, 25).getTime());
  assert.equal(countdownTarget('2026-12-25T18:30'), new Date(2026, 11, 25, 18, 30).getTime());
  assert.equal(countdownTarget('2027-01-01T00:00:00Z'), Date.UTC(2027, 0, 1));
  assert.equal(countdownTarget('2026-02-30'), null);
  const now = new Date(2026, 11, 18, 12).getTime();
  assert.equal(leftText(new Date(2026, 11, 25).getTime(), now), '6 days left');
  assert.equal(leftText(now + 3 * 3_600_000 + 60_000, now), '3 hours left');
  assert.equal(leftText(now - 2 * 86_400_000, now), '2 days ago');
});

/** A rendered widget's region: its role, name and description. */
function region(el: HTMLElement) {
  const root = el as unknown as FakeElement;
  const described = root.getAttribute('aria-describedby');
  const alt = byClass(root, 'sr-only').find((p) => p.getAttribute('id') === described);
  return { role: root.getAttribute('role'), name: root.getAttribute('aria-label'), alt: alt?.textContent, root };
}

test('each kind draws in the shared frame, named and described for screen readers', () => {
  const kinds: [Widget, Node[]][] = [];
  const chart = read(sales) as Chart;
  kinds.push([chart, renderChart(chart)]);
  const pie = read({ kind: 'chart', params: { type: 'pie', labels: ['a', 'b'], series: [{ values: [3, 1] }] } }) as Chart;
  kinds.push([pie, renderChart(pie)]);
  const line = read({
    kind: 'chart',
    params: {
      type: 'line',
      labels: ['a', 'b', 'c'],
      series: [
        { name: 'x', values: [1, 3, 2] },
        { name: 'y', values: [2, 2, 2] },
      ],
    },
  }) as Chart;
  kinds.push([line, renderChart(line)]);
  const stat = read({
    kind: 'stat',
    params: {
      items: [
        { label: 'Custo', value: 13.9, unit: '€', delta: 12 },
        { label: 'Chats', value: 42 },
      ],
    },
  });
  kinds.push([stat, renderStat(stat as Extract<Widget, { kind: 'stat' }>)]);
  const clock = read({ kind: 'clock', params: { zones: ['Europe/Lisbon', 'Asia/Tokyo'] } });
  kinds.push([clock, renderClock(clock as Extract<Widget, { kind: 'clock' }>)]);
  const countdown = read({ kind: 'countdown', params: { to: '2030-01-01', label: 'Ano novo' } });
  kinds.push([countdown, renderCountdown(countdown as Extract<Widget, { kind: 'countdown' }>)]);
  const saved: unknown[] = [];
  const timer = read({ kind: 'timer', params: { seconds: 300, label: 'Chá' } });
  kinds.push([timer, renderTimer(timer as Extract<Widget, { kind: 'timer' }>, { shownAt: Date.now(), state: undefined, save: (s) => saved.push(s) })]);

  for (const [w, body] of kinds) {
    const el = frame({ kind: w.kind, icon: 'chart', title: 'Title', titleIsModel: true, alt: altText(w), body, key: `k-${w.kind}` });
    const r = region(el);
    assert.equal(r.role, 'group', w.kind);
    assert.equal(r.name, 'Title');
    assert.equal(r.alt, altText(w), `${w.kind} is described by its text`);
    assert.ok(r.root.classList.contains(`w-${w.kind}`));
  }
  // The marks: three bars with their values as tooltips, two pie slices, two lines with dots.
  const bars = byClass(kinds[0]![1], 'w-bar');
  assert.equal(bars.length, 3);
  assert.equal(byTag(bars[1], 'title')[0]!.textContent, 'fev: 14 €');
  assert.equal(byTag(kinds[1]![1], 'path').filter((p) => p.classList.contains('w-mark')).length, 2);
  assert.equal(byClass(kinds[2]![1], 'w-line-path').length, 2);
  assert.equal(byClass(kinds[2]![1], 'w-dot').length, 6);
  assert.equal(byClass(kinds[2]![1], 'w-legend').length, 1, 'several series have a legend');
  // Model text is never translated by the page.
  assert.ok(byClass(kinds[0]![1], 'no-translate').length > 0);
  // Figures: a value, its unit and an up arrow.
  assert.equal(byClass(kinds[3]![1], 'w-figure').length, 2);
  assert.equal(byClass(kinds[3]![1], 'w-delta')[0]!.classList.contains('up'), true);
  assert.equal(trend(-1), 'down');
  // Two zones, each a row.
  assert.equal(byClass(kinds[4]![1], 'w-zone').length, 2);
  // The timer runs: its face shows 5:00 and Pause is offered; Pause keeps the state.
  const timerBody = kinds[6]![1];
  assert.equal(byClass(timerBody, 'w-face')[0]!.textContent, '5:00');
  const pause = byTag(timerBody, 'button').find((b) => b.textContent === 'Pause')!;
  pause.fire('click');
  assert.equal((saved[0] as { status: string }).status, 'paused');
  assert.equal(byClass(timerBody, 'w-timer-note')[0]!.textContent, 'Paused');
  assert.ok(byTag(timerBody, 'button').some((b) => b.textContent === 'Resume'));
  assert.equal(byTag(timerBody, 'div').filter((d) => d.getAttribute('aria-live') === 'polite').length, 1);
});

test('a widget that cannot be drawn says so in a sentence, with the reason under Details', () => {
  const el = errorFrame('chart', 'The values do not match the labels.', 'k-err') as unknown as FakeElement;
  assert.equal(el.getAttribute('role'), 'group');
  assert.equal(el.getAttribute('aria-label'), 'Widget not shown');
  assert.match(byClass(el, 'w-error-text')[0]!.textContent, /could not draw/);
  assert.match(byTag(el, 'details')[0]!.textContent, /The values do not match the labels\./);
});
