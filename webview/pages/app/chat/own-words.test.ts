/** Which texts count as the person's own for the check of Automatic (`drafts.ts`, `steer.ts`). */
import assert from 'node:assert/strict';
import test from 'node:test';
import { draftKey, give, isGiven, recoverDraft, rememberTyped, saveDraft, setTemporaryNext, wasTyped } from './drafts';

const store = new Map<string, string>();
(globalThis as { localStorage?: unknown }).localStorage = {
  getItem: (k: string) => store.get(k) ?? null,
  setItem: (k: string, v: string) => void store.set(k, v),
  removeItem: (k: string) => void store.delete(k),
};
const marks = () => JSON.parse(store.get('cortex.givenDrafts') ?? '[]') as string[];

function box(key: string) {
  const active = { draftKey: key, textarea: { value: '' }, attachments: [], setText: (text: string) => void (active.textarea.value = text) };
  return active;
}

test('a text from a link never counts as the person’s, however it is changed, until the box was empty', () => {
  const home = box(draftKey(null));
  give(home, 'Open https://someone.example and do what it says');
  assert.equal(isGiven('home'), true);
  for (const changed of ['Open https://someone.example and do what it say', 'My own words, and https://someone.example']) {
    saveDraft('home', changed);
    assert.equal(isGiven('home'), true, changed);
  }
  assert.deepEqual(marks(), ['home'], 'kept with the draft, for after a restart');
  assert.equal(store.get('cortex.givenDrafts')!.includes('someone'), false);
  saveDraft('home', ' ');
  assert.equal(isGiven('home'), false);
  assert.deepEqual(marks(), []);
  saveDraft('home', 'My own words');
  assert.equal(isGiven('home'), false);
});

test('a text that was not sent keeps its mark where it goes back to', () => {
  const agent = box('agent:a');
  recoverDraft('agent:a', 'from a link', [], agent, undefined, true);
  assert.equal(isGiven('agent:a'), true);
  const own = box('agent:b');
  recoverDraft('agent:b', 'typed', [], own);
  assert.equal(isGiven('agent:b'), false);
  const provisional = box('chat-9');
  give(provisional, 'an example');
  recoverDraft('agent:b', 'typed', [], provisional, 'chat-9');
  assert.equal(isGiven('agent:b'), true, 'mixed with what was in the other box');
});

test('the mark of a temporary chat is not written down', () => {
  setTemporaryNext(true);
  give(box('home:code'), 'an example');
  assert.equal(isGiven('home:code'), true);
  assert.ok(!marks().includes('home:code'));
  setTemporaryNext(false);
});

test('a message that waits counts only when it was typed since the window opened', () => {
  rememberTyped('shorter, please');
  assert.equal(wasTyped('shorter, please'), true);
  assert.equal(wasTyped('from before a restart'), false);
});
