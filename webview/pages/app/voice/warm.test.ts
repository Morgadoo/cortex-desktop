/** Exercise preload through the same button events as a keyboard or mouse user. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { refreshAudioSettings } from './audio';
import { initSpeech, speechButton, warmSpeech } from './warm';
import type { SpeechState } from './feedback';

test('focus and hover share one pending warm while startup is disabled', async (t) => {
  const button = Object.assign(new EventTarget(), { classList: { add() {} }, setAttribute() {}, dataset: { speech: '' }, title: '' });
  let requests = 0;
  let ready!: (state: SpeechState) => void;
  let emit!: (event: { payload: SpeechState }) => void;
  const backend = {
    event: {
      listen: async (_: string, handler: typeof emit) => {
        emit = handler;
      },
    },
    invoke: async (name: string) => {
      if (name === 'chat_audio_settings') return { settings: { stt: { engine: 'builtin', loadAtStart: false } } };
      assert.equal(name, 'chat_speech_warm');
      requests++;
      emit({ payload: { state: 'loading', device: '' } });
      return new Promise<SpeechState>((resolve) => {
        ready = resolve;
      });
    },
  };
  const globals = { window: { __TAURI_INTERNALS__: backend }, document: { querySelectorAll: (selector: string) => (selector === '.speech-mic' ? [button] : []) } };
  for (const [key, value] of Object.entries(globals)) {
    Object.defineProperty(globalThis, key, { value, configurable: true });
    t.after(() => {
      Reflect.deleteProperty(globalThis, key);
    });
  }
  await refreshAudioSettings();
  await initSpeech();
  assert.equal(requests, 0);
  speechButton(button as unknown as HTMLButtonElement);
  button.dispatchEvent(new Event('focus'));
  assert.equal(button.dataset.speech, 'loading');
  button.dispatchEvent(new Event('mouseenter'));
  assert.equal(requests, 1);
  ready({ state: 'ready', device: 'CPU' });
  await warmSpeech();
  assert.equal(button.title, 'Ready on CPU');
  emit({ payload: { state: 'cold', device: '' } });
  assert.equal(button.dataset.speech, 'cold');
});
