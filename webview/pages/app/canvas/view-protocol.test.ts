/** The host side of MCP Apps (R6.10, D5): the handshake, the input and result, calls, size, refusals. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { callToolResult, handleView, MAX_HEIGHT, MIN_HEIGHT, PROTOCOL_VERSION, type ViewSession, ViewError } from './view-protocol';

const RESULT = { content: [{ type: 'text', text: 'Sunny' }], structuredContent: { temp: 21 } };

function session(): { session: ViewSession; heights: number[] } {
  const heights: number[] = [];
  return {
    heights,
    session: { token: 'tok', conversationId: 'chat-1', toolName: 'forecast', arguments: { city: 'Porto' }, result: RESULT, context: { theme: 'light', locale: 'pt' }, resize: (h) => heights.push(h) },
  };
}

function run(s: ViewSession, message: { id?: number; method: string; params?: unknown }, viewCall = async (): Promise<unknown> => RESULT) {
  const posted: unknown[] = [];
  const calls: unknown[][] = [];
  const done = handleView(
    s,
    { id: message.id, method: message.method, params: message.params },
    (m) => posted.push(m),
    {
      viewCall: async (...a) => {
        calls.push(a);
        return viewCall();
      },
    },
    '1.0.0'
  );
  return { posted, calls, done };
}

test('ui/initialize gets the version, only the capabilities offered, and the context', async () => {
  const { session: s } = session();
  const { posted, done } = run(s, { id: 1, method: 'ui/initialize', params: { protocolVersion: PROTOCOL_VERSION, appInfo: { name: 'w', version: '1' }, appCapabilities: {} } });
  await done;
  const reply = posted[0] as { id: number; result: { protocolVersion: string; hostInfo: unknown; hostCapabilities: Record<string, unknown>; hostContext: Record<string, unknown> } };
  assert.equal(reply.id, 1);
  assert.equal(reply.result.protocolVersion, '2026-01-26');
  assert.deepEqual(reply.result.hostInfo, { name: 'Cortex', version: '1.0.0' });
  assert.deepEqual(Object.keys(reply.result.hostCapabilities).sort(), ['logging', 'sandbox', 'serverTools']);
  assert.deepEqual(reply.result.hostCapabilities.sandbox, { permissions: {}, csp: {} });
  assert.equal(reply.result.hostContext.displayMode, 'inline');
  assert.equal(reply.result.hostContext.theme, 'light');
  assert.deepEqual(reply.result.hostContext.toolInfo, { tool: { name: 'forecast' } });
});

test('initialized brings the tool input, then its result, once', async () => {
  const { session: s } = session();
  const first = run(s, { method: 'ui/notifications/initialized' });
  await first.done;
  assert.deepEqual(first.posted, [
    { jsonrpc: '2.0', method: 'ui/notifications/tool-input', params: { arguments: { city: 'Porto' } } },
    { jsonrpc: '2.0', method: 'ui/notifications/tool-result', params: RESULT },
  ]);
  const again = run(s, { method: 'ui/notifications/initialized' });
  await again.done;
  assert.equal(again.posted.length, 0);
});

test('tools/call goes to the backend with the view token and chat; a refusal is an error', async () => {
  const { session: s } = session();
  const ok = run(s, { id: 4, method: 'tools/call', params: { name: 'refresh', arguments: { a: 1 } } });
  await ok.done;
  assert.deepEqual(ok.calls, [['tok', 'chat-1', 'refresh', { a: 1 }]]);
  assert.deepEqual(ok.posted, [{ jsonrpc: '2.0', id: 4, result: RESULT }]);
  const refused = run(s, { id: 5, method: 'tools/call', params: { name: 'refresh' } }, async () => {
    throw new Error('`refresh` is for the assistant only; an interface cannot call it.');
  });
  await refused.done;
  assert.deepEqual((refused.posted[0] as { error: unknown }).error, { code: ViewError.Refused, message: '`refresh` is for the assistant only; an interface cannot call it.' });
  const bad = run(s, { id: 6, method: 'tools/call', params: { arguments: {} } });
  await bad.done;
  assert.equal(bad.calls.length, 0);
  assert.equal((bad.posted[0] as { error: { code: number } }).error.code, ViewError.InvalidParams);
});

test('what Cortex does not offer is refused, and notifications it does not use are dropped', async () => {
  const { session: s } = session();
  for (const method of ['ui/open-link', 'ui/message', 'ui/update-model-context', 'resources/read', 'sampling/createMessage', 'ui/request-display-mode', 'ui/download-file']) {
    const r = run(s, { id: 9, method, params: { url: 'https://evil.example' } });
    await r.done;
    assert.equal((r.posted[0] as { error: { code: number } }).error.code, ViewError.UnknownMethod, method);
    assert.equal(r.calls.length, 0);
  }
  const log = run(s, { method: 'notifications/message', params: { level: 'info', data: 'x' } });
  await log.done;
  assert.equal(log.posted.length, 0);
  const ping = run(s, { id: 10, method: 'ping' });
  await ping.done;
  assert.deepEqual(ping.posted, [{ jsonrpc: '2.0', id: 10, result: {} }]);
});

test('size changes are followed within limits', async () => {
  const { session: s, heights } = session();
  for (const height of [300, 5, 99999, Number.NaN, -1]) await run(s, { method: 'ui/notifications/size-changed', params: { width: 400, height } }).done;
  assert.deepEqual(heights, [300, MIN_HEIGHT, MAX_HEIGHT]);
});

test("a step's output becomes a CallToolResult", () => {
  assert.deepEqual(callToolResult(JSON.stringify(RESULT)), RESULT);
  assert.deepEqual(callToolResult('plain'), { content: [{ type: 'text', text: 'plain' }] });
  assert.deepEqual(callToolResult('{"a":1}'), { content: [{ type: 'text', text: '{"a":1}' }] });
  assert.deepEqual(callToolResult(null), { content: [{ type: 'text', text: '' }] });
});
