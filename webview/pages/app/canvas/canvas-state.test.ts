import assert from 'node:assert/strict';
import test from 'node:test';
import { canvasIssue, canvasTitle } from './canvas-state';

const part = { kind: 'tool', name: 'canvas', callId: 't', arguments: { id: 'existing', kind: 'app' }, output: null, isError: false } as const;

test('only an active call is pending and only a matching receipt can open a preview', () => {
  assert.equal(canvasIssue(part, true), null);
  assert.ok(canvasIssue(part, false));
  const output = JSON.stringify({ id: 'existing', version: 2 });
  assert.equal(canvasIssue({ ...part, output }, false), null);
  assert.ok(canvasIssue({ ...part, output, isError: true }, true));
  for (const invalid of ['bad', '{}', 'null', '{"id":"other","version":2}', '{"id":"existing","version":0}']) assert.ok(canvasIssue({ ...part, output: invalid }, true));
});

test('failed saves never show a giant title, an active loader or backend diagnostic', () => {
  assert.equal(canvasTitle('  A chart  '), 'A chart');
  for (const bad of ['<html>not a name</html>', 'x'.repeat(30000), 'abc\nxyz']) assert.equal(canvasTitle(bad), null);
  for (const live of [true, false]) {
    const issue = (output: string) => canvasIssue({ ...part, output, isError: true }, live) ?? '';
    assert.match(issue('Give the canvas content.'), /right field/);
    assert.match(issue('Missing canvas content. Omit title.'), /right field/);
    assert.match(issue('Canvas storage is locked.'), /keychain/);
    assert.equal(issue('private path: encrypted and locked').includes('private path'), false);
  }
});
