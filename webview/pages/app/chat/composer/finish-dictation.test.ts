/** Exercise the real composer finish handler without microphone or model access. */
import test from 'node:test';
import assert from 'node:assert/strict';
import type { Composer } from './composer';
import { finishDictation, streams } from './finish-dictation';

function recording() {
  const events: string[] = [];
  let resolve!: (text: string) => void;
  const final = new Promise<string>((done) => {
    resolve = done;
  });
  const composer = {
    el: { isConnected: true },
    dictated: {},
    conversationId: 'original',
    recorder: {
      stop: async () => {
        events.push('stop');
        return new Blob();
      },
    },
    phrases: { finish: () => final },
    focus() {},
    renderBar() {},
    endLive() {
      events.push('end');
    },
    submit() {
      events.push('send');
    },
  } as unknown as Composer;
  return { composer, events, resolve };
}

test('Send and Enter during one recording submit exactly once after the final', async () => {
  const { composer, events, resolve } = recording();
  const click = finishDictation.call(composer, true);
  await finishDictation.call(composer, true);
  assert.equal(composer.transcribing, true);
  assert.deepEqual(events, ['stop']);
  resolve('text');
  await click;
  assert.deepEqual(events, ['stop', 'end', 'send']);
  assert.equal(composer.transcribing, false);
});
test('A streamed take commits the service final once and closes before sending', async () => {
  const { composer, events } = recording();
  composer.phrases = null;
  const take = { stop: async () => new Blob([new Uint8Array(2000)]), cancel() {} };
  composer.recorder = take;
  assert.ok(composer.dictated);
  composer.dictated.commit = (text) => events.push(text);
  streams.set(take, {
    onPcm() {},
    finish: async () => 'service final',
    cancel: () => events.push('close'),
  });
  await finishDictation.call(composer, true);
  assert.deepEqual(events, ['service final', 'close', 'end', 'send']);
});

test('Stop and a chat switch both prevent submission', async () => {
  for (const send of [false, true]) {
    const { composer, events, resolve } = recording();
    const done = finishDictation.call(composer, send);
    if (send) composer.conversationId = 'different';
    resolve('text');
    await done;
    assert.deepEqual(events, ['stop', 'end']);
  }
});
