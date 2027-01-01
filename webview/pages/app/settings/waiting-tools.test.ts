import assert from 'node:assert/strict';
import test from 'node:test';
import { accessRows, type WaitingTool, whyItWaits } from './waiting-tools';

const none = { httpHosts: [], readPrefixes: [], writePrefixes: [], tools: [], credentials: [] };

test('each reason says what to do', () => {
  const says = (kind: WaitingTool['kind']) => whyItWaits({ kind, seen: 'x', access: none, until: null });
  assert.match(says('noKey'), /Unlock the keychain and restart Cortex, or approve/);
  assert.match(says('notAsApproved'), /approve it again/);
});

test('all that a tool may reach is listed before it is approved', () => {
  assert.deepEqual(accessRows({ kind: 'noKey', seen: 'x', access: none, until: null }), []);
  const access = { httpHosts: ['a.example'], readPrefixes: ['in'], writePrefixes: ['out'], tools: ['other'], credentials: ['a.example=KEY'] };
  assert.deepEqual(
    accessRows({ kind: 'noKey', seen: 'x', access, until: null }).map(([, items]) => items[0]),
    Object.values(access).map(([first]) => first)
  );
});
