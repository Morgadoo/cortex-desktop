/** Deterministic recording boundaries and asynchronous finalization. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { agreement, phrases } from './phrases';
import { segments } from './segments';
import { encodeWav } from './wav';
import { micFeedback, shouldWarm } from './feedback';

const half = new Float32Array(8000);
test('long silence retains half a second before onset and never creates a silent phrase', () => {
  const pcm = segments();
  pcm.push(new Float32Array(32000), false);
  assert.deepEqual(pcm.read(false, true), []);
  pcm.push(half, true);
  pcm.push(half, false);
  const [phrase] = pcm.read(false, true);
  assert.equal(phrase?.start, 24000);
  assert.equal(phrase?.wav.size, 48044);
  assert.deepEqual(pcm.read(true, false), []);
});
test('ring clears on failure and the tooltip names the actual device', () => {
  for (const state of ['cold', 'loading', 'ready', 'error'] as const) {
    const mic = micFeedback({ state, device: 'GPU — Arc' });
    assert.equal(mic.ring, state);
    assert.equal(mic.title.includes('Arc'), state === 'ready');
    assert.equal(mic.title.includes('Loading'), state === 'loading');
  }
});
test('agreement compares adjacent hypotheses by whole words', () => {
  assert.equal(agreement('uma vez', 'uma voz'), 3);
  assert.equal(agreement('voz', 'vozes'), 0);
});
test('a slow preview cannot queue another, overwrite a final or delay Send', async () => {
  const pcm = segments();
  const shown: string[] = [];
  let resolve!: (s: string) => void;
  let previews = 0;
  const sizes: number[] = [];
  const session = phrases(
    pcm.read,
    async (wav, live, history) => {
      if (live) {
        previews++;
        return new Promise<string>((done) => {
          resolve = done;
        });
      }
      assert.equal(history, sizes.length ? 'sim' : '');
      sizes.push(wav.size);
      return 'sim';
    },
    (text) => shown.push(text)
  );
  pcm.push(half, true);
  const slow = session.tick();
  await session.tick();
  assert.equal(previews, 1);
  pcm.push(half, false);
  await session.tick();
  pcm.push(half, true);
  assert.deepEqual(await Promise.all([session.finish(), session.finish()]), ['sim sim', '']);
  resolve('late');
  await slow;
  assert.deepEqual(shown, ['sim', 'sim']);
  assert.deepEqual(sizes, [32044, 16044]);
});
test('15 second cap, silent stop and failed final retry keep exact ranges', async () => {
  const pcm = segments();
  pcm.push(new Float32Array(15 * 16000), true);
  let calls = 0;
  const session = phrases(
    pcm.read,
    async (wav) => {
      assert.equal(wav.size, 480044);
      if (++calls === 1) throw Error();
      return 'ok';
    },
    () => {}
  );
  await session.tick();
  pcm.push(half, false);
  assert.equal(await session.finish(), 'ok');
  assert.equal(calls, 2);
});
test('cancel invalidates pending finals and failed previews do not consume audio', async () => {
  const pcm = segments();
  pcm.push(half, true);
  const session = phrases(
    pcm.read,
    async (_, live) => {
      if (live) throw Error();
      return 'late';
    },
    () => assert.fail()
  );
  await session.tick();
  const done = session.finish();
  session.cancel();
  assert.equal(await done, '');
});

test('startup opt-out still allows interactive warming and providers never preload', () => {
  assert.equal(shouldWarm('builtin', true), true);
  assert.equal(shouldWarm('builtin', true, false), false);
  assert.equal(shouldWarm('builtin', false, false), true);
  assert.equal(shouldWarm('provider', false), false);
});

test('after a failure, what is not text yet is one recording and can be asked for again', async () => {
  const at = (value: number) => encodeWav(new Float32Array(1600).fill(value), 16000);
  const said = [0.25, 0.5, 0.75].map((value, start) => ({ start, wav: at(value), closed: true }));
  let here = 1;
  const session = phrases(
    () => said.splice(0),
    async (wav) => {
      if (!here--) throw Error();
      return String(Math.round((new DataView(await wav.arrayBuffer()).getInt16(44, true) / 0x7fff) * 100));
    },
    () => {}
  );
  assert.equal(await session.finish().catch(() => 'failed'), 'failed');
  const rest = encodeWav(
    Float32Array.from({ length: 3200 }, (_, i) => (i < 1600 ? 0.5 : 0.75)),
    16000
  );
  assert.deepEqual(await session.unheard().arrayBuffer(), await rest.arrayBuffer());
  here = 2;
  assert.equal(await session.finish(), '25 50 75');
});
