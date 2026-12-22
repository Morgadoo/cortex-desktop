import assert from 'node:assert/strict';
import test from 'node:test';
import { api } from './api';

const calls: string[] = [];
let answers: Record<string, unknown> = {};
Object.assign(globalThis, {
  window: {
    __TAURI_INTERNALS__: {
      invoke: (command: string, args?: { storageChecked?: boolean }) => {
        const name = command === 'chat_send' ? `send ${args?.storageChecked}` : command;
        calls.push(name);
        return name in answers ? Promise.reject(answers[name]) : Promise.resolve();
      },
    },
  },
});

const send = async (rejections: Record<string, unknown>) => {
  calls.length = 0;
  answers = rejections;
  const error = await api.send({ conversationId: 'c', text: 'Hi', model: 'm', speed: 'fast', approval: 'ask' }).then(
    () => null,
    (e: unknown) => e
  );
  return { error, calls: [...calls] };
};

test('a send tries the keychain again once, and only when storage is locked', async () => {
  assert.deepEqual(await send({}), { error: null, calls: ['send false'] });
  assert.deepEqual(await send({ 'send false': 'Choose a model first.' }), { error: 'Choose a model first.', calls: ['send false'] });
  assert.deepEqual(await send({ 'send false': 'storage-locked' }), { error: null, calls: ['send false', 'chat_retry_storage', 'send true'] });
  assert.deepEqual(await send({ 'send false': 'storage-locked', chat_retry_storage: 'why' }), { error: 'why', calls: ['send false', 'chat_retry_storage'] });
});
