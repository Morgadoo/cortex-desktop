/** The mini-app bridge (R5.10 D7, R6.10 D6 and D9): who it answers, what it refuses, when it asks the person. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { type AppAnswer, AppBridge, BridgeError, CONNECTION_NOT_ALLOWED, type ConnectionAnswer, MAX_IN_FLIGHT, NOT_ALLOWED, SANDBOX_ORIGIN, TOO_MANY, userText } from './app-bridge';
import type { ViewSession } from './view-protocol';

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
    appModel: async ({ id }, text, maxTokens) => {
      calls.push({ id, text, maxTokens });
      const next = answers.shift();
      if (!next) throw new Error('no answer left');
      return next;
    },
    grant: async ({ id }) => void granted.push(id),
    ask: async (title) => {
      asked.push(title);
      return allow;
    },
  });
  const win = appWindow();
  bridge.register({ contentWindow: win, isConnected: true }, { id: 'art-1', version: 1 });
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
  assert.equal(await bridge.handle({ source: stranger, origin: 'null', data: sampling('hello') }), false);
  assert.equal(await bridge.handle({ source: null, origin: 'null', data: sampling('hello') }), false);
  assert.equal(stranger.posted.length, 0);
  assert.equal(calls.length, 0);
});

test('anything that is not JSON-RPC 2.0 is ignored, even from an app', async () => {
  const { bridge, win } = setup([]);
  assert.equal(await bridge.handle({ source: win, origin: 'null', data: 'hello' }), false);
  assert.equal(await bridge.handle({ source: win, origin: 'null', data: { method: 'sampling/createMessage', id: 1 } }), false);
  assert.equal(win.posted.length, 0);
});

test('an unknown method is refused with -32601', async () => {
  const { bridge, win, calls } = setup([]);
  assert.equal(await bridge.handle({ source: win, origin: 'null', data: { jsonrpc: '2.0', id: 7, method: 'resources/read', params: {} } }), true);
  assert.equal(calls.length, 0);
  const reply = win.posted[0] as { id: number; error: { code: number } };
  assert.equal(reply.id, 7);
  assert.equal(reply.error.code, BridgeError.UnknownMethod);
  assert.equal(BridgeError.UnknownMethod, -32601);
});

test('an approved app gets the text back in the sampling shape', async () => {
  const { bridge, win, calls, asked } = setup([{ status: 'answered', text: 'Olá', model: 'fast-model' }]);
  await bridge.handle({ source: win, origin: 'null', data: sampling('Say hello', 'r-1') });
  assert.deepEqual(calls, [{ id: 'art-1', text: 'Say hello', maxTokens: 200 }]);
  assert.equal(asked.length, 0);
  assert.deepEqual(win.posted, [{ jsonrpc: '2.0', id: 'r-1', result: { role: 'assistant', content: { type: 'text', text: 'Olá' }, model: 'fast-model' } }]);
});

test('needsApproval asks the person; Allow grants and calls again', async () => {
  const { bridge, win, calls, asked, granted } = setup([
    { status: 'needsApproval', title: 'Budget' },
    { status: 'answered', text: 'done', model: 'm' },
  ]);
  await bridge.handle({ source: win, origin: 'null', data: sampling('Sum it') });
  assert.deepEqual(asked, ['Budget']);
  assert.deepEqual(granted, ['art-1']);
  assert.equal(calls.length, 2);
  assert.equal((win.posted[0] as { result: { content: { text: string } } }).result.content.text, 'done');
});

test("Don't allow replies with an error and does not ask again for that app", async () => {
  const { bridge, win, calls, asked, granted } = setup([{ status: 'needsApproval', title: 'Budget' }], false);
  await bridge.handle({ source: win, origin: 'null', data: sampling('Sum it', 1) });
  await bridge.handle({ source: win, origin: 'null', data: sampling('Again', 2) });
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
  bridge.register({ contentWindow: win, isConnected: true }, { id: 'art-2', version: 1 });
  await bridge.handle({ source: win, origin: 'null', data: sampling('x') });
  assert.deepEqual((win.posted[0] as { error: unknown }).error, { code: -32000, message: 'This app did not ask to use a model.' });
});

test('a frame taken off the page is no longer answered', async () => {
  const bridge = new AppBridge({ appModel: async () => ({ status: 'answered', text: 't', model: 'm' }), grant: async () => {}, ask: async () => true });
  const win = appWindow();
  const frame = { contentWindow: win as unknown, isConnected: true };
  bridge.register(frame, { id: 'art-3', version: 1 });
  assert.equal(await bridge.handle({ source: win, origin: 'null', data: sampling('a') }), true);
  frame.isConnected = false;
  assert.equal(await bridge.handle({ source: win, origin: 'null', data: sampling('b') }), false);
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

/* R6.10: origin checks, the `connections` capability, and MCP servers' interfaces. */

test('a registered frame is answered only with the sandbox origin', async () => {
  const { bridge, win, calls } = setup([{ status: 'answered', text: 'hi', model: 'm' }]);
  for (const origin of ['cortexapp://localhost', 'http://cortexapp.localhost', 'https://evil.example', '', undefined]) {
    assert.equal(await bridge.handle({ source: win, origin, data: sampling('hello') }), false, String(origin));
  }
  assert.equal(win.posted.length, 0);
  assert.equal(calls.length, 0);
  assert.equal(await bridge.handle({ source: win, origin: SANDBOX_ORIGIN, data: sampling('hello') }), true);
  assert.equal(calls.length, 1);
});

/** A bridge for an app with Ligações: `answers` in order, the person's answer to each question. */
function connections(answers: ConnectionAnswer[], allow = true) {
  const calls: { id: string; connection: string | null; name: string; args: Record<string, unknown> }[] = [];
  const asked: string[] = [];
  const granted: string[] = [];
  const bridge = new AppBridge({
    appModel: async () => ({ status: 'answered', text: '', model: '' }),
    grant: async ({ id }, capability) => void granted.push(`${id} ${capability}`),
    ask: async () => true,
    appConnection: async ({ id }, connection, name, args) => {
      calls.push({ id, connection, name, args });
      const next = answers.shift();
      if (!next) throw new Error('no answer left');
      return next;
    },
    askConnection: async (title, label) => {
      asked.push(`${title} · ${label}`);
      return allow;
    },
  });
  const win = appWindow();
  bridge.register({ contentWindow: win, isConnected: true }, { id: 'art-1', version: 1 });
  return { bridge, win, calls, asked, granted };
}

const toolsCall = (name: string, args: unknown = {}, connection?: string, id: number | string = 1) => ({ jsonrpc: '2.0', id, method: 'tools/call', params: { name, arguments: args, ...(connection ? { connection } : {}) } });
const NEEDS: ConnectionAnswer = { status: 'needsApproval', title: 'Panel', server: 'news', label: 'News' };
const RESULT = { content: [{ type: 'text', text: 'rain' }] };

test('an approved Ligação answers with the tool result', async () => {
  const { bridge, win, calls, asked } = connections([{ status: 'answered', result: RESULT }]);
  await bridge.handle({ source: win, origin: 'null', data: toolsCall('headlines', { q: 'x' }, 'news', 'c-1') });
  assert.deepEqual(calls, [{ id: 'art-1', connection: 'news', name: 'headlines', args: { q: 'x' } }]);
  assert.equal(asked.length, 0);
  assert.deepEqual(win.posted, [{ jsonrpc: '2.0', id: 'c-1', result: RESULT }]);
});

test('an unapproved Ligação asks once; Allow grants that Ligação and calls again', async () => {
  const { bridge, win, calls, asked, granted } = connections([NEEDS, { status: 'answered', result: RESULT }]);
  await bridge.handle({ source: win, origin: 'null', data: toolsCall('headlines') });
  assert.deepEqual(asked, ['Panel · News']);
  assert.deepEqual(granted, ['art-1 connection:news']);
  assert.equal(calls.length, 2);
  assert.deepEqual((win.posted[0] as { result: unknown }).result, RESULT);
});

test("Don't allow a Ligação refuses and does not ask again", async () => {
  const { bridge, win, calls, asked, granted } = connections([NEEDS, NEEDS], false);
  await bridge.handle({ source: win, origin: 'null', data: toolsCall('headlines', {}, undefined, 1) });
  await bridge.handle({ source: win, origin: 'null', data: toolsCall('headlines', {}, undefined, 2) });
  assert.deepEqual(asked, ['Panel · News']);
  assert.equal(granted.length, 0);
  assert.equal(calls.length, 2, 'the backend is asked, the person is not');
  for (const reply of win.posted as { error: { message: string } }[]) assert.equal(reply.error.message, CONNECTION_NOT_ALLOWED);
});

test("an undeclared Ligação: the backend's refusal reaches the app and nobody is asked", async () => {
  const bridge = new AppBridge({
    appModel: async () => ({ status: 'answered', text: '', model: '' }),
    grant: async () => {},
    ask: async () => true,
    appConnection: async () => {
      throw 'This app did not ask to use that connection.';
    },
    askConnection: async () => assert.fail('the person must not be asked'),
  });
  const win = appWindow();
  bridge.register({ contentWindow: win, isConnected: true }, { id: 'art-2', version: 1 });
  await bridge.handle({ source: win, origin: 'null', data: toolsCall('events', {}, 'calendar') });
  assert.deepEqual((win.posted[0] as { error: unknown }).error, { code: BridgeError.Refused, message: 'This app did not ask to use that connection.' });
});

test('a call without a tool name or with arguments that are not an object is refused', async () => {
  const { bridge, win, calls } = connections([]);
  await bridge.handle({ source: win, origin: 'null', data: toolsCall('', {}) });
  await bridge.handle({ source: win, origin: 'null', data: toolsCall('x', [1, 2]) });
  assert.equal(calls.length, 0);
  assert.equal(win.posted.length, 2);
});

test('a frame may have only a few calls waiting at once', async () => {
  let release: () => void = () => {};
  const gate = new Promise<void>((r) => (release = r));
  let started = 0;
  const bridge = new AppBridge({
    appModel: async () => ({ status: 'answered', text: '', model: '' }),
    grant: async () => {},
    ask: async () => true,
    appConnection: async () => {
      started += 1;
      await gate;
      return { status: 'answered', result: RESULT };
    },
  });
  const win = appWindow();
  bridge.register({ contentWindow: win, isConnected: true }, { id: 'art-1', version: 1 });
  const waiting = Array.from({ length: MAX_IN_FLIGHT }, (_, i) => bridge.handle({ source: win, origin: 'null', data: toolsCall('a', {}, undefined, i) }));
  await bridge.handle({ source: win, origin: 'null', data: toolsCall('a', {}, undefined, 'over') });
  assert.equal(started, MAX_IN_FLIGHT);
  assert.deepEqual(win.posted, [{ jsonrpc: '2.0', id: 'over', error: { code: BridgeError.Refused, message: TOO_MANY } }]);
  release();
  await Promise.all(waiting);
  // Once answered, the frame may call again.
  await bridge.handle({ source: win, origin: 'null', data: toolsCall('a', {}, undefined, 'after') });
  assert.equal(started, MAX_IN_FLIGHT + 1);
});

/** A bridge with one registered interface. */
function view() {
  const viewCalls: { token: string; conversationId: string; name: string; args: Record<string, unknown> }[] = [];
  const bridge = new AppBridge({
    appModel: async () => assert.fail('an interface has no model'),
    grant: async () => {},
    ask: async () => true,
    appConnection: async () => assert.fail('an interface is not an app'),
    viewCall: async (token, conversationId, name, args) => {
      viewCalls.push({ token, conversationId, name, args });
      return RESULT;
    },
    version: '1.2.3',
  });
  const win = appWindow();
  const heights: number[] = [];
  const session: ViewSession = { token: 'tok', conversationId: 'chat-1', toolName: 'forecast', arguments: { city: 'Porto' }, result: RESULT, context: { theme: 'dark' }, resize: (h) => heights.push(h) };
  const frame = { contentWindow: win, isConnected: true };
  bridge.registerView(frame, session);
  return { bridge, win, frame, viewCalls, heights };
}

test("an interface's tools/call goes to its own server by its token, not by what it says", async () => {
  const { bridge, win, viewCalls } = view();
  await bridge.handle({ source: win, origin: 'null', data: { jsonrpc: '2.0', id: 3, method: 'tools/call', params: { name: 'refresh', arguments: { a: 1 }, connection: 'calendar' } } });
  assert.deepEqual(viewCalls, [{ token: 'tok', conversationId: 'chat-1', name: 'refresh', args: { a: 1 } }]);
  assert.deepEqual(win.posted, [{ jsonrpc: '2.0', id: 3, result: RESULT }]);
});

test('an interface may not ask the model', async () => {
  const { bridge, win } = view();
  await bridge.handle({ source: win, origin: 'null', data: sampling('hello', 9) });
  assert.equal((win.posted[0] as { error: { code: number } }).error.code, BridgeError.UnknownMethod);
});

test('a forgotten interface is no longer answered', async () => {
  const { bridge, win, frame, viewCalls } = view();
  bridge.forget(frame);
  assert.equal(await bridge.handle({ source: win, origin: 'null', data: { jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name: 'x' } } }), false);
  assert.equal(viewCalls.length, 0);
});

test("a save goes to the app of the frame, and an interface's to nobody", async () => {
  const stored: string[] = [];
  const bridge = new AppBridge({
    appModel: async () => assert.fail('no model'),
    grant: async () => {},
    ask: async () => true,
    viewCall: async () => RESULT,
    storage: async (id) => void stored.push(id),
  });
  const save = (id: string) => ({ jsonrpc: '2.0', method: 'cortex/storage', params: { id, copy: 'c', revision: 0, values: {} } });
  const app = appWindow();
  const view = appWindow();
  bridge.register({ contentWindow: app, isConnected: true }, { id: 'art-1', version: 1 });
  bridge.registerView({ contentWindow: view, isConnected: true }, { token: 't', conversationId: 'c', toolName: 'x', arguments: {}, result: RESULT, context: { theme: 'dark' }, resize: () => {} });
  await bridge.handle({ source: app, origin: 'null', data: save('another') });
  await bridge.handle({ source: view, origin: 'null', data: save('art-1') });
  await bridge.handle({ source: appWindow(), origin: 'null', data: save('art-1') });
  assert.deepEqual(stored, ['art-1']);
});

/**
 * A bridge over a backend that allows from the version a permission was given to on, with two frames
 * of one app: `older` runs version 1 and `current` version 2.
 */
function twoVersions(allow: () => boolean | Promise<boolean>) {
  let from = Number.POSITIVE_INFINITY;
  const asked: number[] = [];
  const granted: string[] = [];
  const bridge = new AppBridge({
    appModel: async ({ version }) => (version >= from ? { status: 'answered', text: 'ok', model: 'm' } : { status: 'needsApproval', title: `v${version}` }),
    grant: async ({ version }, capability) => {
      granted.push(`${version} ${capability}`);
      from = version;
    },
    ask: async (title) => {
      asked.push(Number(title.slice(1)));
      return allow();
    },
    appConnection: async ({ version }) => (version >= from ? { status: 'answered', result: RESULT } : { ...NEEDS, title: `v${version}` }),
    askConnection: async (title) => {
      asked.push(Number(title.slice(1)));
      return allow();
    },
  });
  const [older, current] = [appWindow(), appWindow()];
  bridge.register({ contentWindow: older, isConnected: true }, { id: 'art-1', version: 1 });
  bridge.register({ contentWindow: current, isConnected: true }, { id: 'art-1', version: 2 });
  const says = async (source: ReturnType<typeof appWindow>, data: unknown = sampling('hi')) => {
    await bridge.handle({ source, origin: 'null', data });
    return 'result' in (source.posted[source.posted.length - 1] as object);
  };
  return { older, current, says, asked, granted };
}

test('a permission is asked for and given to the version in the frame', async () => {
  for (const data of [sampling('hi'), toolsCall('headlines')]) {
    const { older, current, says, asked, granted } = twoVersions(() => true);
    assert.equal(await says(current, data), true);
    assert.equal(await says(older, data), true);
    assert.deepEqual(asked, [2, 1], 'the older version asks for itself');
    assert.deepEqual(
      granted.map((g) => g.split(' ')[0]),
      ['2', '1']
    );
  }
});

test("Don't allow to an older version leaves the allowed one working, and is not asked again", async () => {
  const answers = [true, false];
  const { older, current, says, asked } = twoVersions(() => answers.shift() ?? assert.fail('asked too often'));
  assert.equal(await says(current), true);
  assert.equal(await says(older), false);
  assert.equal(await says(current), true);
  assert.equal(await says(older), false);
  assert.deepEqual(asked, [2, 1]);
});

test("Don't allow holds for the versions made after it", async () => {
  const { older, current, says, asked } = twoVersions(() => false);
  assert.equal(await says(older), false);
  assert.equal(await says(current), false);
  assert.deepEqual(asked, [1]);
});
