/** Synthetic monotonic ticks only, without speech or playback devices. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { latencyHistory } from './latency';

test('empty history, nearest ranks and bounded retention per turn', () => {
  const history = latencyHistory(() => 200);
  assert.ok(history.summary().every((s) => !s.count && s.p50 === undefined && s.p95 === undefined));
  for (let i = 101; i > 0; i--) history.begin(i).finish(true);
  assert.deepEqual(history.summary()[0], { stage: 'pause', count: 100, p50: 50, p95: 95 });
});

test('first playback includes the pause even when a tool acknowledgement precedes text', () => {
  let time = 1000;
  const history = latencyHistory(() => time);
  const turn = history.begin(900);
  for (const event of ['final', 'busy', 'speak', 'playing', 'idle', 'text', 'playing'] as const) {
    time += 10;
    turn.mark(event);
  }
  turn.finish(true);
  turn.finish(true);
  assert.deepEqual(
    history.summary().map((s) => [s.stage, s.count, s.p50]),
    [
      ['pause', 1, 900],
      ['transcription', 1, 10],
      ['response', 1, 50],
      ['tools', 1, 30],
      ['synthesis', 1, 10],
      ['total', 1, 940],
    ]
  );
});

test('missing, reversed and invalid intervals are absent; zero is a sample', () => {
  let time = 50;
  const history = latencyHistory(() => time);
  const turn = history.begin(NaN);
  turn.mark('text');
  turn.mark('busy');
  time++;
  turn.mark('final');
  turn.mark('speak');
  turn.mark('playing');
  turn.finish(true);
  assert.deepEqual(
    history.summary().map((s) => s.p95),
    [undefined, 1, undefined, undefined, 0, undefined]
  );
});

test('interruption and reset invalidate outstanding callbacks', () => {
  const history = latencyHistory();
  history.begin(1).finish(true);
  const pending = history.begin(2);
  history.reset();
  pending.finish(true);
  const interrupted = history.begin(3);
  interrupted.mark('playing');
  interrupted.finish(false);
  interrupted.mark('text');
  interrupted.finish(true);
  assert.ok(history.summary().every((s) => !s.count));
});
