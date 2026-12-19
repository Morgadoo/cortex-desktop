/** A saved limit stop keeps the queue under manual control and suppresses paid suggestions. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { finishQueue, queued, setQueue } from './queue';

for (const limit of ['cost', 'monthly', 'time', 'steps', undefined] as const) {
  test(`automatic actions after ${limit ?? 'normal'} completion`, () => {
    const id = limit ?? 'normal';
    const calls: string[] = [];
    const saved = limit ? { limitStop: { limit, at: 1 } } : {};
    const finish = () =>
      finishQueue(id, true, saved, {
        renderChips: () => calls.push('render'),
        send: (text, chat) => calls.push(`send ${text} to ${chat}`),
        suggest: (chat) => calls.push(`suggest for ${chat}`),
      });
    finish();
    assert.deepEqual(calls, limit ? [] : ['suggest for normal']);
    calls.length = 0;
    setQueue(id, ['first', 'second']);
    finish();
    assert.deepEqual(calls, limit ? ['render'] : ['render', 'send first to normal']);
    assert.deepEqual(queued.get(id), limit ? ['first', 'second'] : ['second']);
    setQueue(id, []);
  });
}

test('a failed reload cannot start a paid turn', () => {
  const actions = { renderChips: () => {}, send: () => assert.fail('sent'), suggest: () => assert.fail('suggested') };
  finishQueue('unknown', true, undefined, actions);
  setQueue('unknown', ['wait']);
  finishQueue('unknown', true, undefined, actions);
  assert.deepEqual(queued.get('unknown'), ['wait']);
  setQueue('unknown', []);
});
