/** A failed reply's card: the app's sentence outside, the service's own words only under Details. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { byClass, installFakeDom } from '../../../testing/fake-dom';
import { providerError } from './error-text';
import { failedCard } from './error-card';
import { failureCard } from './resume-card';

installFakeDom();

const card = (message: string) => failedCard(message, []);

test('a service’s answer shows its sentence, and its words only under Details', () => {
  const sentence = 'The provider account is out of credit.';
  const el = card(`${sentence} (HTTP 403: Insufficient account balance)`);
  const [details] = byClass(el, 'error-details');
  assert.equal(byClass(details!, 'no-translate')[0]!.textContent, 'HTTP 403: Insufficient account balance');
  assert.ok(el.textContent!.includes(sentence));
  assert.equal(el.textContent!.split('Insufficient').length, 2, 'the raw words appear once');
  assert.equal(el.textContent!.includes(`${sentence} (`), false);
});

test('only the app’s own sentences are split from their details', () => {
  assert.deepEqual(providerError('The provider account is out of credit. (HTTP 402: a (b))'), { said: 'The provider account is out of credit.', detail: 'HTTP 402: a (b)' });
  assert.equal(providerError('Something else (HTTP 402: a)'), null);
});

test('a model on this computer that stopped is started again first, or changed for another', () => {
  const el = failureCard('chat', 'The model on this computer stopped. Press Continue to start it again; if it keeps stopping, pick a smaller model. (The local model server stopped unexpectedly.\nout of memory)', ['local/qwen3.5-9b']);
  assert.equal(/provider|service/.test(el.textContent!), false);
  assert.equal(byClass(byClass(el, 'error-details')[0]!, 'no-translate')[0]!.textContent, 'The local model server stopped unexpectedly.\nout of memory');
  const [first, second] = byClass(el, 'btn');
  assert.ok(first!.className.includes('btn-primary') && first!.textContent!.includes('Continue'));
  assert.ok(second!.className.includes('btn-secondary') && second!.textContent!.includes('another model'));
});

test('a chat opened again shows the same card, with a way to continue', () => {
  const el = failureCard('chat', 'The provider is limiting requests; wait a moment and continue. (HTTP 429: slow down)');
  assert.ok(el.textContent!.includes('The provider is limiting requests; wait a moment and continue.'));
  assert.equal(byClass(byClass(el, 'error-details')[0]!, 'no-translate')[0]!.textContent, 'HTTP 429: slow down');
  assert.ok(byClass(el, 'error-actions')[0]!.textContent!.includes('Continue'));
});
