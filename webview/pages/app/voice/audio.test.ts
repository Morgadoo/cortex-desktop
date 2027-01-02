/** Read aloud: what the app says must stay here is read only by a voice of this computer. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { speakText } from './audio';

test('text that stays is read by a voice of this computer or not at all', async (t) => {
  const asked: unknown[] = [];
  const spoken: { text: string; voice?: { name: string } }[] = [];
  const far = { name: 'Far', localService: false, default: true };
  const near = { name: 'Near', localService: true, default: false };
  let voices = [far, near];
  let answer: Record<string, unknown> = {};
  const speech = Object.assign(new EventTarget(), { getVoices: () => voices, cancel() {}, speak: (u: (typeof spoken)[0]) => void spoken.push(u) });
  const Utterance = class {
    voice?: { name: string };
    constructor(public text: string) {}
  };
  const invoke = async (_: string, args: unknown) => {
    asked.push(args);
    return answer;
  };
  const window = { speechSynthesis: speech, __TAURI_INTERNALS__: { invoke } };
  for (const [key, value] of Object.entries({ window, speechSynthesis: speech, SpeechSynthesisUtterance: Utterance })) {
    Object.defineProperty(globalThis, key, { value, configurable: true });
    t.after(() => {
      Reflect.deleteProperty(globalThis, key);
    });
  }
  const browser = (here: boolean) => ({ kind: 'browser', text: 'Words', rate: 1, voice: 'Far', here });

  answer = browser(false);
  await speakText('Words', 'chat-1');
  assert.equal((asked[0] as { chat: string }).chat, 'chat-1');
  assert.equal((asked[0] as { manual: boolean }).manual, false);
  assert.equal(spoken.pop()?.voice?.name, 'Far');

  answer = browser(true);
  await speakText('Words', 'chat-1', undefined, undefined, true);
  assert.equal((asked[1] as { manual: boolean }).manual, true);
  assert.equal(spoken.pop()?.voice?.name, 'Near');

  voices = [far];
  const why = await speakText('Words', null).catch((e) => String(e));
  assert.match(String(why), /no voice of its own/);
  assert.equal(spoken.length, 0);
});
