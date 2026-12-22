import assert from 'node:assert/strict';
import test from 'node:test';
import { byClass, byTag, installFakeDom } from '../../../testing/fake-dom';
import type { ChatEvent } from '../core/api';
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
  const notice = new RetryNotice(0);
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
  const notice = new RetryNotice(Date.now());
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
