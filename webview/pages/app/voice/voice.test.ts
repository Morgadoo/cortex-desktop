/** Live voice mode: what stays here unheard ends the conversation instead of failing at each phrase. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { installFakeDom } from '../../../testing/fake-dom';
import { installFakeMic, settled } from '../../../testing/fake-mic';
import { startVoiceConversation, voiceActive } from './voice';

test('a phrase that stays here unheard closes voice mode and the microphone', async () => {
  installFakeDom();
  const { mic, AudioContext } = installFakeMic();
  const body = { append() {} };
  Object.assign(document, { querySelector: () => null, querySelectorAll: () => [], addEventListener() {}, removeEventListener() {}, body });
  const MutationObserver = class {
    observe() {}
    disconnect() {}
  };
  const matchMedia = () => ({ matches: true, addEventListener() {}, removeEventListener() {} });
  Object.assign(globalThis, { window: { AudioContext, matchMedia, setTimeout: () => 0 }, matchMedia, MutationObserver, cancelAnimationFrame() {} });
  const heard: number[] = [];
  let answer: () => Promise<string | null> = () => Promise.reject('The service did not answer.');
  const sent: string[] = [];
  const hear = (audio: Blob) => {
    heard.push(audio.size);
    return answer();
  };
  startVoiceConversation({ hear, send: async (text) => !!sent.push(text), answer: async () => null });
  await settled();
  assert.equal(mic.open, 1);
  mic.phrase();
  await settled();
  assert.ok(voiceActive(), 'another failure listens again, as before');
  answer = async () => null;
  mic.phrase();
  await settled();
  assert.equal(heard.length, 2);
  assert.ok(heard.every((size) => size > 1000));
  assert.deepEqual([voiceActive(), mic.open, sent], [false, 0, []]);
});
