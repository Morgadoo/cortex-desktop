import assert from 'node:assert/strict';
import test from 'node:test';
import { byClass, byTag, installFakeDom } from '../../../testing/fake-dom';
import type { ChatEvent } from '../core/api';
import { timeLabel } from '../core/clock';
import { applyEvent, state } from '../core/state';
import { LiveThinking } from './live-thinking';
import { RetryNotice, retryWhen } from './retry-notice';

installFakeDom();
Object.assign(globalThis, { window: { setInterval: () => 1 } });

test('the notice counts down to the next attempt, then says it is under way', () => {
  const retry = { reason: 'busy', attempt: 2, attempts: 3, until: 10_000 } as const;
  assert.equal(retryWhen(retry, 6000), 'Trying again in 4s (2 of 3)…');
  assert.equal(retryWhen(retry, 9500), 'Trying again in 1s (2 of 3)…');
  assert.equal(retryWhen(retry, 10_000), 'Trying again (2 of 3)…');
  const notice = new RetryNotice(false, 0, 'c');
  assert.equal(notice.update(retry, 6400), 600);
  const loader = byClass(notice.el, 'ld')[0];
  const words = byTag(notice.el, 'span').find((s) => s.textContent === 'The model’s service is busy.')!;
  const text = words.childNodes[0];
  assert.equal(notice.update(retry, 7000), 1000);
  assert.equal(words.childNodes[0], text, 'only what changed is written');
  assert.equal(notice.update(retry, 10_000), 0);
  assert.equal(byClass(notice.el, 'ld')[0], loader, 'the loader does not start over');
  assert.match(notice.el.textContent!, /The model’s service is busy\. Trying again \(2 of 3\)…/);
});

test('a page that hears of the retry late counts to the same moment', () => {
  const conversationId = 'retry-chat';
  const events = [
    { type: 'started', conversationId },
    { type: 'retrying', conversationId, reason: 'unreachable', attempt: 3, attempts: 3, until: 10_000 },
  ] satisfies ChatEvent[];
  // The window was reopened: the backend replays what the turn streamed so far.
  for (const event of events) applyEvent(event);
  const retry = state.live.get(conversationId)!.retry!;
  assert.equal(retryWhen(retry, 9000), 'Trying again in 1s (3 of 3)…');
  state.live.delete(conversationId);
});

test('the notice takes the place of "Thinking…" in the same line, and gives it back', () => {
  const view = new LiveThinking(Date.now());
  const summary = byTag(view.el, 'summary')[0]!;
  const line = summary.textContent;
  view.el.open = true;
  const notice = new RetryNotice(false, Date.now(), 'c');
  notice.update({ reason: 'unreachable', attempt: 2, attempts: 3, until: 0 }, 1);
  view.interrupt(notice.el);
  assert.match(summary.textContent!, /^The model’s service isn’t answering\. Trying again \(2 of 3\)…/);
  assert.equal(summary.textContent!.includes('Thinking'), false);
  view.interrupt(null);
  assert.equal(summary.textContent, line);
  assert.equal(view.el.open, true);
  assert.equal(byTag(view.el, 'summary')[0], summary);
  // Once the answer began, the line is the thought's.
  view.update('First', Date.now());
  view.interrupt(notice.el);
  assert.match(summary.textContent!, /^Thinking/);
});

test('the long wait says since when, counts in minutes and offers what can be done', async () => {
  const since = Date.UTC(2026, 0, 5, 17, 13);
  const until = since + 600_000;
  const retry = { reason: 'busy', attempt: 5, attempts: 0, until, since } as const;
  const at = timeLabel(since);
  assert.equal(retryWhen(retry, until - 252_000), `No answer since ${at}. Next try in 4:12.`);
  assert.equal(retryWhen(retry, until - 1), `No answer since ${at}. Next try in 0:01.`);
  assert.equal(retryWhen(retry, until), `No answer since ${at}. Trying again…`);
  const asked: [string, unknown][] = [];
  Object.assign(window, { __TAURI__: { core: { invoke: async (name: string, args: unknown) => void asked.push([name, args]) } } });
  const notice = new RetryNotice(true, 0, 'c');
  const [now] = byTag(notice.below, 'button') as unknown as HTMLButtonElement[];
  assert.equal(byTag(new RetryNotice(false, 0, 'c').below, 'button').length, 0, 'a short wait has nothing to hurry');
  notice.update(retry, until - 252_000);
  assert.equal(now!.disabled, false);
  for (const pressed of byTag(notice.below, 'button')) pressed.fire('click');
  await new Promise((done) => setTimeout(done));
  assert.deepEqual(asked, [
    ['chat_try_now', { conversationId: 'c' }],
    ['chat_cancel', { conversationId: 'c' }],
  ]);
  notice.update(retry, until);
  assert.equal(now!.disabled, true, 'the call is under way');
});

test('the words of a call that broke off are taken back, and only those', () => {
  const conversationId = 'withdrawn-chat';
  const say = (type: 'text' | 'reasoning', text: string): ChatEvent => ({ type, conversationId, text });
  applyEvent({ type: 'started', conversationId });
  applyEvent(say('text', 'Before. '));
  const live = state.live.get(conversationId)!;
  const shown = () => live.parts.map((p) => (p.kind === 'text' || p.kind === 'reasoning' ? p.text : p.kind));
  // The next call's text joined the same part, as after a message sent during the reply.
  applyEvent(say('text', 'Olá 👋'));
  applyEvent({ type: 'withdrawn', conversationId, text: 6, reasoning: 0 });
  assert.deepEqual(shown(), ['Before. ']);
  assert.equal(live.rewound, 1);
  applyEvent({ type: 'toolStart', conversationId, callId: '1', name: 'read_file', arguments: {} });
  for (const event of [say('reasoning', 'Hm. '), say('text', 'So'), say('reasoning', 'Wait')]) applyEvent(event);
  applyEvent({ type: 'withdrawn', conversationId, text: 2, reasoning: 8 });
  assert.deepEqual(shown(), ['Before. ', 'tool']);
  assert.equal(live.starts.length, 2);
  // Never past a step, whatever the count says.
  applyEvent({ type: 'withdrawn', conversationId, text: 99, reasoning: 0 });
  assert.deepEqual(shown(), ['Before. ', 'tool']);
  state.live.delete(conversationId);
});

test('a page the chat keeps as an app leaves the message it was written in', () => {
  const conversationId = 'kept-page';
  const page = '<!doctype html>\n<html><script>1</script></html>';
  const texts = () => state.live.get(conversationId)!.parts.map((p) => (p.kind === 'text' ? p.text : p.kind));
  applyEvent({ type: 'text', conversationId, text: `Here is the page:\n\n\`\`\`html\n${page}\n\`\`\`\n\nOpen it.` });
  applyEvent({ type: 'toolStart', conversationId, callId: 'other', name: 'canvas', arguments: { id: 'a', try: [] } });
  assert.match(texts()[0]!, /doctype/, 'another call takes nothing out');
  applyEvent({ type: 'toolStart', conversationId, callId: 'keep', name: 'canvas', arguments: { kind: 'app', content: page } });
  assert.deepEqual(texts(), ['Here is the page:\n\nOpen it.', 'tool', 'tool']);
  assert.equal(state.live.get(conversationId)!.rewound, 1, 'what was drawn goes');
  state.live.delete(conversationId);
});
