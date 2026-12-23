/** The engine is told once what a message will go with, and only when a model here may read it. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { sent, writing } from './read-ahead';

const told: Record<string, unknown>[] = [];
Object.assign(globalThis, {
  window: {
    __TAURI_INTERNALS__: {
      invoke: (command: string, args: { request: Record<string, unknown> }) => {
        assert.equal(command, 'chat_read_ahead');
        told.push(args.request);
        return Promise.reject(new Error('nothing to read'));
      },
    },
  },
});

const turn = { conversationId: 'c', model: 'local/qwen3.5-4b', approval: 'ask' };
const count = () => told.splice(0).length;

test('the first letter tells the engine, the next ones do not', () => {
  writing('H', turn);
  assert.equal(told[0]!.conversationId, 'c');
  assert.equal(told[0]!.approval, 'ask');
  assert.equal('text' in told[0]!, false, 'the words stay in the box');
  writing('Hello', turn);
  assert.equal(count(), 1);
});

test('another option or the next message tells it again; an empty box does not', () => {
  writing('Hello', { ...turn, approval: 'plan' });
  assert.equal(count(), 1);
  sent();
  assert.equal(count(), 0);
  writing('And', { ...turn, approval: 'plan' });
  assert.equal(count(), 1);
  writing(' ', turn);
  assert.equal(count(), 0);
});

test('a model elsewhere, or one not known yet, reads nothing ahead', () => {
  for (const model of ['openai/gpt-5.5', 'auto/router', 'ollama/qwen3', null]) writing('Hello', { ...turn, model });
  writing('Hello', null);
  assert.equal(count(), 0);
  writing('Hello', { conversationId: null, model: 'profile/fast' });
  assert.match(String(told[0]!.conversationId), /^[\w-]{8,}$/, 'a new chat gets an id of its own');
  assert.equal(count(), 1);
});
