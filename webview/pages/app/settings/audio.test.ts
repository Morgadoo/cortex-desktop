import assert from 'node:assert/strict';
import test from 'node:test';
import { byClass, byTag, installFakeDom } from '../../../testing/fake-dom';
import { audioCards } from './audio';
import type { CardContext } from './card';

test('Mistral presets load only on request and preserve the saved model and voice', async () => {
  installFakeDom();
  const calls: string[] = [];
  const invoke = async (command: string, args: { engine?: string }) => {
    calls.push(command);
    if (command === 'chat_audio_settings') {
      return {
        mistralSpeech: ['suggested', 'chosen'],
        settings: { stt: { engine: 'off' }, tts: { engine: 'mistral', mistralModel: 'chosen', mistralVoice: 'voice_480', speed: 1 } },
      };
    }
    assert.equal(command, 'chat_audio_voices');
    assert.equal(args.engine, 'mistral');
    return [
      ['voice_1787', 'Mary'],
      ['voice_480', 'Gabriela — pt'],
    ];
  };
  Object.assign(globalThis, { window: { __TAURI_INTERNALS__: { invoke } } });
  const ctx: CardContext = { once: (_, load) => load(), redraw() {}, close() {} };
  const card = await audioCards['text-to-speech'](ctx);
  assert.deepEqual(calls, ['chat_audio_settings']);
  assert.equal(/automatically|API key/.test(card.textContent ?? ''), false);
  const load = byTag(card, 'button').find((b) => b.textContent === 'Load Mistral voices');
  assert.ok(load);
  Object.defineProperty(load, 'isConnected', { value: true });
  Object.assign(byClass(card, 'audio-fields')[0]!, { querySelector: () => null });
  load.fire('click');
  await new Promise((resolve) => setTimeout(resolve, 0));
  assert.deepEqual(calls, ['chat_audio_settings', 'chat_audio_voices']);
  const selected = byTag(card, 'option')
    .filter((el) => el.getAttribute('selected') !== null)
    .map((el) => el.textContent);
  assert.deepEqual(selected, ['Mistral', 'chosen', 'Gabriela — Portuguese (region unspecified)']);
});
