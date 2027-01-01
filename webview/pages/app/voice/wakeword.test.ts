/** The wake word with Private on and no model here: nothing is heard, and the person is told once. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { type FakeElement, installFakeDom } from '../../../testing/fake-dom';
import { installFakeMic, settled } from '../../../testing/fake-mic';
import { startWakeWord, stopWakeWord } from './wakeword';

test('a wake word that cannot be heard says why once, in the window and on the desktop', async (t) => {
  installFakeDom();
  const { mic, AudioContext } = installFakeMic();
  const shown: string[] = [];
  Object.assign(document, { querySelector: () => null, querySelectorAll: () => [], hasFocus: () => false, body: { append: (el: FakeElement) => void shown.push(el.textContent) } });
  const told: unknown[] = [];
  let answer: () => Promise<string> = () => Promise.reject('[speech-stays] Private is on.');
  const invoke = (command: string, args: { body: string; place?: unknown }) => {
    if (command === 'chat_notify') return Promise.resolve(void told.push(args.body));
    assert.equal(command, 'chat_transcribe');
    assert.equal(args.place, undefined, 'it belongs to no chat');
    return answer();
  };
  Object.assign(globalThis, { window: { AudioContext, setTimeout: () => 0, __TAURI_INTERNALS__: { invoke } } });
  const woke: string[] = [];
  await startWakeWord((request) => woke.push(request));
  t.after(stopWakeWord);
  const say = async () => {
    mic.phrase();
    await settled();
  };
  await say();
  await say();
  assert.deepEqual([shown, told], [['Private is on.'], ['Private is on.']]);
  // Any other failure of one phrase is let go, as before.
  answer = () => Promise.reject('The service did not answer.');
  await say();
  assert.equal(shown.length, 1);
  // Heard again, and then not: that is news.
  answer = async () => 'Hey Cortex, what is on today?';
  await say();
  assert.equal(woke.length, 1);
  answer = () => Promise.reject('[speech-stays] Private is on.');
  await say();
  assert.equal(shown.length, 2);
});
