/** Reading answers aloud by themselves: one that no voice may read does not silence the others. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { type FakeElement, installFakeDom } from '../../../testing/fake-dom';
import { refreshAudioSettings } from '../voice/audio';
import { autoPlay } from './speech';

test('a confidential answer without a voice here leaves auto-play on for the other chats', async () => {
  installFakeDom();
  const shown: string[] = [];
  const body = { append: (el: FakeElement) => void shown.push(el.textContent) };
  Object.assign(document, { querySelector: () => null, querySelectorAll: () => [], body });
  const spoken: string[] = [];
  const far = { name: 'Far', localService: false, default: true };
  const speech = Object.assign(new EventTarget(), { getVoices: () => [far], cancel() {}, speak: (u: { text: string }) => void spoken.push(u.text) });
  const Utterance = class {
    constructor(public text: string) {}
  };
  const invoke = async (command: string, args: { text: string; chat: string }) => {
    if (command === 'chat_audio_settings') return { settings: { tts: { autoPlay: true, engine: 'openai', speed: 1 } } };
    return { kind: 'browser', text: args.text, rate: 1, voice: 'Far', here: args.chat === 'closed' };
  };
  const window = { speechSynthesis: speech, setTimeout: () => 0, __TAURI_INTERNALS__: { invoke } };
  Object.assign(globalThis, { window, speechSynthesis: speech, SpeechSynthesisUtterance: Utterance });
  await refreshAudioSettings();
  for (const [text, chat] of [
    ['secret', 'closed'],
    ['secret again', 'closed'],
    ['open', 'open'],
  ] as const) {
    autoPlay(text, chat);
    await new Promise((resolve) => setTimeout(resolve, 20));
  }
  assert.deepEqual(spoken, ['open']);
  assert.equal(shown.length, 1, 'told once for the chat');
});
