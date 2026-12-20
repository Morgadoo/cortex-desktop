/** Composer dictation without a microphone, model or webview. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { captions, silenceHint, speechModel } from './feedback';
import { startRecording } from './dictation';

test('quiet input shows help after three seconds; sound and stop clear the timer', (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'], now: 0 });
  const changes: boolean[] = [];
  const hint = silenceHint((visible) => changes.push(visible));
  t.mock.timers.tick(2999);
  hint.level(0.001);
  assert.deepEqual(changes, [false]);
  t.mock.timers.tick(1);
  hint.level(0.5);
  hint.stop();
  t.mock.timers.tick(4000);
  assert.deepEqual(changes, [false, true, false]);
});

test('multilingual weights follow RAM, GPU and compiled engines', () => {
  assert.equal(speechModel(16384, false, true), 'whisper-turbo-q5');
  assert.equal(speechModel(8192, true, true), 'whisper-turbo-q5');
  assert.equal(speechModel(8192, false, true), 'whisper-small-q5');
  assert.equal(speechModel(0, false, false), 'whisper-base');
  assert.equal(speechModel(32768, false, false), 'whisper-large-v3-turbo');
});

test('speech windows append in order, ignore silence and drop late guesses', async () => {
  const chunks = [null, ...['Bom', 'dia', 'tarde'].map((text, start) => ({ start, wav: new Blob([text]) }))];
  const shown: string[] = [];
  const live = captions(
    () => chunks.shift() ?? null,
    (audio) => audio.text(),
    (text) => shown.push(text)
  );
  await live.tick();
  await Promise.all([live.tick(), live.tick()]);
  await live.tick();
  const pending = live.tick();
  live.stop();
  await pending;
  assert.deepEqual(shown, ['Bom', 'Bom dia']);
});

test('only overlapping guesses are replaced, even when separate windows sound identical', async () => {
  const guesses = ['Teste de sol', 'Teste de som, teste de som, teste de som', '1 2 3 4 5 6 7 8 9 10', 'Teste de som', 'Teste de som'];
  let result = '';
  let i = 0;
  const live = captions(
    () => ({ start: Math.max(0, i - 1), wav: new Blob([guesses[i++]!]) }),
    (wav) => wav.text(),
    (text) => (result = text)
  );
  for (const _ of guesses) await live.tick();
  assert.equal(result, 'Teste de som, teste de som, teste de som 1 2 3 4 5 6 7 8 9 10 Teste de som Teste de som');
});

test('the analyser drives the meter and consuming speech windows preserves the final WAV', async (t) => {
  const node = { connect() {}, disconnect() {} };
  const processor = { ...node, onaudioprocess: (_: unknown) => {} };
  let released = false;
  let amplitude = 0;
  class Context {
    sampleRate = 16000;
    createMediaStreamSource = () => node;
    createScriptProcessor = () => processor;
    createGain = () => ({ ...node, gain: { value: 1 } });
    createAnalyser = () => ({ ...node, getFloatTimeDomainData: (data: Float32Array) => data.fill(amplitude) });
    close() {}
  }
  const stream = {
    getTracks: () => [
      {
        stop: () => {
          released = true;
        },
      },
    ],
  };
  const globals = { window: { AudioContext: Context }, navigator: { mediaDevices: { getUserMedia: async () => stream } } };
  for (const [key, value] of Object.entries(globals)) {
    const previous = Object.getOwnPropertyDescriptor(globalThis, key);
    Object.defineProperty(globalThis, key, { value, configurable: true });
    t.after(() => {
      if (previous) Object.defineProperty(globalThis, key, previous);
      else Reflect.deleteProperty(globalThis, key);
    });
  }
  const levels: number[] = [];
  const recording = await startRecording({ onLevel: (v) => levels.push(v) });
  const push = () =>
    processor.onaudioprocess({
      inputBuffer: { getChannelData: () => new Float32Array(16000).fill(amplitude) },
      outputBuffer: { getChannelData: () => new Float32Array(16000) },
    });
  push();
  assert.equal(recording.chunk?.(), null);
  assert.equal(recording.hasSound?.(), false);
  amplitude = 0.0625;
  push();
  assert.deepEqual(levels, [0, 0.5]);
  assert.equal(recording.hasSound?.(), true);
  const first = recording.chunk?.();
  assert.equal(first?.wav.size, 32044);
  push();
  const second = recording.chunk?.();
  assert.equal(second?.start, first?.start);
  assert.equal(second?.wav.size, 64044);
  push();
  assert.notEqual(recording.chunk?.()?.start, first?.start);
  assert.equal(recording.chunk?.(), null);
  assert.equal((await recording.stop()).size, 128044);
  assert.equal(released, true);

  // Segmented capture never depends on model readiness. Without Silero IPC, use energy.
  const local = await startRecording({ segment: true });
  push();
  await local.stop();
  assert.equal(local.phrases?.(true, false)[0]?.wav.size, 32044);
  assert.deepEqual(local.phrases?.(true, false), []);
});
