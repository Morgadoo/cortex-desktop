/** The mini-app model bridge (R5.10, D7): who it answers, what it refuses, when it asks the person. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { type AppAnswer, AppBridge, BridgeError, NOT_ALLOWED, userText } from './app-bridge';

/** An app's window: what the bridge posted back to it. */
function appWindow() {
  const posted: unknown[] = [];
  return { posted, postMessage: (message: unknown) => posted.push(message) };
}

/** A bridge with fake calls: `answers` in order, and the person's answer to the question. */
function setup(answers: AppAnswer[], allow = true) {
  const calls: { id: string; text: string; maxTokens: number | null }[] = [];
  const asked: string[] = [];
  const granted: string[] = [];
  const bridge = new AppBridge({
    appModel: async (id, text, maxTokens) => {
      calls.push({ id, text, maxTokens });
      const next = answers.shift();
      if (!next) throw new Error('no answer left');
      return next;
    },
    grant: async (id) => void granted.push(id),
    ask: async (title) => {
      asked.push(title);
      return allow;
    },
  });
  const win = appWindow();
  bridge.register({ contentWindow: win, isConnected: true }, 'art-1');
  return { bridge, win, calls, asked, granted };
}

const sampling = (text: string, id: number | string = 1) => ({
  jsonrpc: '2.0',
  id,
  method: 'sampling/createMessage',
  params: { messages: [{ role: 'user', content: { type: 'text', text } }], maxTokens: 200 },
});

test('a message from a window no registered frame holds is ignored', async () => {
  const { bridge, calls } = setup([{ status: 'answered', text: 'hi', model: 'm' }]);
  const stranger = appWindow();
  assert.equal(await bridge.handle({ source: stranger, data: sampling('hello') }), false);
  assert.equal(await bridge.handle({ source: null, data: sampling('hello') }), false);
  assert.equal(stranger.posted.length, 0);
  assert.equal(calls.length, 0);
});

test('anything that is not JSON-RPC 2.0 is ignored, even from an app', async () => {
  const { bridge, win } = setup([]);
  assert.equal(await bridge.handle({ source: win, data: 'hello' }), false);
  assert.equal(await bridge.handle({ source: win, data: { method: 'sampling/createMessage', id: 1 } }), false);
  assert.equal(win.posted.length, 0);
});

test('an unknown method is refused with -32601', async () => {
  const { bridge, win, calls } = setup([]);
  assert.equal(await bridge.handle({ source: win, data: { jsonrpc: '2.0', id: 7, method: 'tools/call', params: {} } }), true);
  assert.equal(calls.length, 0);
  const reply = win.posted[0] as { id: number; error: { code: number } };
  assert.equal(reply.id, 7);
  assert.equal(reply.error.code, BridgeError.UnknownMethod);
  assert.equal(BridgeError.UnknownMethod, -32601);
});

test('an approved app gets the text back in the sampling shape', async () => {
  const { bridge, win, calls, asked } = setup([{ status: 'answered', text: 'Olá', model: 'fast-model' }]);
  await bridge.handle({ source: win, data: sampling('Say hello', 'r-1') });
  assert.deepEqual(calls, [{ id: 'art-1', text: 'Say hello', maxTokens: 200 }]);
  assert.equal(asked.length, 0);
  assert.deepEqual(win.posted, [{ jsonrpc: '2.0', id: 'r-1', result: { role: 'assistant', content: { type: 'text', text: 'Olá' }, model: 'fast-model' } }]);
});

test('needsApproval asks the person; Allow grants and calls again', async () => {
  const { bridge, win, calls, asked, granted } = setup([
    { status: 'needsApproval', title: 'Budget' },
    { status: 'answered', text: 'done', model: 'm' },
  ]);
  await bridge.handle({ source: win, data: sampling('Sum it') });
  assert.deepEqual(asked, ['Budget']);
  assert.deepEqual(granted, ['art-1']);
  assert.equal(calls.length, 2);
  assert.equal((win.posted[0] as { result: { content: { text: string } } }).result.content.text, 'done');
});

test("Don't allow replies with an error and does not ask again for that app", async () => {
  const { bridge, win, calls, asked, granted } = setup([{ status: 'needsApproval', title: 'Budget' }], false);
  await bridge.handle({ source: win, data: sampling('Sum it', 1) });
  await bridge.handle({ source: win, data: sampling('Again', 2) });
  assert.deepEqual(asked, ['Budget']);
  assert.equal(granted.length, 0);
  assert.equal(calls.length, 1);
  for (const reply of win.posted as { error: { code: number; message: string } }[]) {
    assert.equal(reply.error.code, BridgeError.Refused);
    assert.equal(reply.error.message, NOT_ALLOWED);
  }
});

test("the backend's refusal reaches the app as an error", async () => {
  const bridge = new AppBridge({
    appModel: async () => {
      throw 'This app did not ask to use a model.';
    },
    grant: async () => {},
    ask: async () => true,
  });
  const win = appWindow();
  bridge.register({ contentWindow: win, isConnected: true }, 'art-2');
  await bridge.handle({ source: win, data: sampling('x') });
  assert.deepEqual((win.posted[0] as { error: unknown }).error, { code: -32000, message: 'This app did not ask to use a model.' });
});

test('a frame taken off the page is no longer answered', async () => {
  const bridge = new AppBridge({ appModel: async () => ({ status: 'answered', text: 't', model: 'm' }), grant: async () => {}, ask: async () => true });
  const win = appWindow();
  const frame = { contentWindow: win as unknown, isConnected: true };
  bridge.register(frame, 'art-3');
  assert.equal(await bridge.handle({ source: win, data: sampling('a') }), true);
  frame.isConnected = false;
  assert.equal(await bridge.handle({ source: win, data: sampling('b') }), false);
});

test('the user text parts are joined; other roles and types are not sent', () => {
  assert.equal(
    userText({
      messages: [
        { role: 'user', content: { type: 'text', text: 'one' } },
        { role: 'assistant', content: { type: 'text', text: 'skip' } },
        {
          role: 'user',
          content: [
            { type: 'image', data: 'x' },
            { type: 'text', text: 'two' },
          ],
        },
      ],
    }),
    'one\n\ntwo'
  );
  assert.equal(userText({ messages: [] }), null);
  assert.equal(userText(null), null);
});
