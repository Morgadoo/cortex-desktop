/** Stream boundaries, tool feedback and playback without an audio device. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { playbackQueue, speakable, voiceReply } from './reply';
import { setVoicePauseMs, voicePauseMs } from './dictation';
import { inputCheck } from './signal';

test('release before completion, keeping abbreviations, decimals and the final fragment', () => {
  const lines: string[] = [];
  const push = speakable((text) => lines.push(text));
  push('O Sr. Dr. Silva pagou 1.');
  assert.deepEqual(lines, []);
  push('234,50 €. Vale 3.14? Ainda');
  assert.deepEqual(lines, ['O Sr. Dr. Silva pagou 1.234,50 €.', 'Vale 3.14?']);
  push(' há mais', true);
  assert.equal(lines[2], 'Ainda há mais');
});

test('a chunk boundary cannot turn a number inside a paragraph into a list marker', () => {
  const lines: string[] = [];
  const push = speakable((text) => lines.push(text));
  push('Quanto? ');
  push('42. E depois? ');
  push('متى؟ Agora.', true);
  assert.deepEqual(lines, ['Quanto?', '42.', 'E depois?', 'متى؟', 'Agora.']);
});

test('lists and fenced or indented code across arbitrary chunk boundaries', () => {
  const source =
    '1. **Primeiro**\n2. Segundo!\n```rs\nsecret. Hide!\n```\n    hidden. Here.\n>     hidden. Here.\n> ~~~\n> hidden.\n> ~~~\n- ```js\n  hidden. Again.\n  ```\n1. > ~~~js\n   > hidden. Again.\n   > ~~~\nFim.\n```\nnever. Spoken.';
  for (let size = 1; size <= source.length; size++) {
    const lines: string[] = [];
    const push = speakable((text) => lines.push(text));
    for (let i = 0; i < source.length; i += size) push(source.slice(i, i + size));
    push('', true);
    assert.deepEqual(lines, ['Primeiro', 'Segundo!', 'Fim.']);
  }
});

test('only the bound chat speaks, once for overlapping tools, then flushes its tail', () => {
  const lines: string[] = [];
  const states: boolean[] = [];
  const send = voiceReply(
    'a',
    (s) => lines.push(s),
    'Checking',
    (busy) => states.push(busy),
    (ok, seen) => assert.ok(ok && seen)
  );
  send({ type: 'text', conversationId: 'b', text: 'Wrong. ' });
  for (const callId of ['1', '2']) send({ type: 'toolStart', conversationId: 'a', callId, name: 'test', arguments: {} });
  for (const callId of ['1', '2']) send({ type: 'toolEnd', conversationId: 'a', callId, output: 'hidden', isError: false });
  send({ type: 'text', conversationId: 'a', text: 'Done. Tail' });
  assert.deepEqual(lines, ['Checking', 'Done.']);
  send({ type: 'done', conversationId: 'a', cancelled: false });
  assert.deepEqual(lines, ['Checking', 'Done.', 'Tail']);
  assert.deepEqual(states, [true, true, true, false]);
});

test('queue waits for playback and drops pending speech when stopped', async () => {
  const played: string[] = [];
  const speaking: boolean[] = [];
  let finish!: () => void;
  const queue = playbackQueue(
    async (text) => {
      played.push(text);
      return {
        done: new Promise<void>((resolve) => {
          finish = resolve;
        }),
        stop: () => finish(),
      };
    },
    (item) => speaking.push(!!item),
    (e) => assert.fail(String(e))
  );
  queue.add('first');
  queue.add('second');
  queue.add('third');
  await new Promise((resolve) => setTimeout(resolve, 0));
  assert.deepEqual(played, ['first']);
  finish();
  await new Promise((resolve) => setTimeout(resolve, 0));
  queue.stop();
  await queue.drain();
  assert.deepEqual(played, ['first', 'second']);
  assert.deepEqual(speaking, [true, false, true, false]);
});

test('cancellation while synthesizing prevents late playback and skips the next sentence', async () => {
  const events: string[] = [];
  const queue = playbackQueue(
    async (line, signal) => {
      events.push(line);
      await new Promise<void>((resolve) => signal.addEventListener('abort', () => resolve()));
      return { done: Promise.resolve(), stop: () => events.push('stopped') };
    },
    () => assert.fail('unexpected playback'),
    (e) => assert.fail(String(e))
  );
  queue.add('first');
  queue.add('second');
  await Promise.resolve();
  queue.stop();
  await queue.drain();
  assert.deepEqual(events, ['first', 'stopped']);
});

test('voice pause defaults to 700 ms, keeps saved values and rejects invalid ones', () => {
  const g = globalThis as { localStorage?: unknown };
  const previous = g.localStorage;
  let stored: string | null = null;
  g.localStorage = {
    getItem: () => stored,
    setItem: (_: string, value: string) => {
      stored = value;
    },
  };
  try {
    assert.equal(voicePauseMs(), 700);
    setVoicePauseMs(1300);
    assert.equal(voicePauseMs(), 1300);
    setVoicePauseMs(499);
    assert.equal(voicePauseMs(), 700);
  } finally {
    g.localStorage = previous;
  }
});

test('only a silent microphone warns at three seconds', (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'], now: 0 });
  let warnings = 0;
  const silent = inputCheck(() => warnings++);
  inputCheck(() => warnings++).signal(0.02);
  inputCheck(() => warnings++).stop();
  silent.signal(0.01);
  t.mock.timers.tick(2999);
  assert.equal(warnings, 0);
  t.mock.timers.tick(1);
  assert.equal(warnings, 1);
  assert.ok(silent.signal(0.1));
});
