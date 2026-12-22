import assert from 'node:assert/strict';
import test from 'node:test';
import type { Part } from '../core/api';
import { canvasIssue, canvasStandsAlone, canvasTitle, readsCanvas } from './canvas-state';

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
    assert.equal(canvasIssue({ ...part, output: 'Canvas storage is locked. Do not retry.', isError: true }, live), '', 'the reply gives the cause');
    assert.match(issue('private path: encrypted and locked'), /keychain/);
    assert.equal(issue('private path: encrypted and locked').includes('private path'), false);
  }
});

test('repeated failures show one card and a corrected one none', () => {
  const failed: Part = { ...part, arguments: { kind: 'app' }, output: 'Missing canvas content.', isError: true };
  const saved: Part = { ...part, output: '{"id":"existing","version":1}' };
  const alone = (parts: Part[]) => parts.map((_, i) => canvasStandsAlone(parts, i));
  assert.deepEqual(alone([failed, failed, failed, { kind: 'text', text: 'I stopped.' }]), [false, false, true, false]);
  assert.deepEqual(alone([failed, saved]), [false, true]);
  assert.deepEqual(alone([saved, failed]), [true, true]);
  const read: Part = { ...part, arguments: { id: 'existing', read: { find: 'total' } }, output: '[Lines 1 to 9 of 40]' };
  assert.deepEqual(alone([read, saved, read]), [false, true, false], 'reading a part opens nothing');
  assert.ok(readsCanvas(read) && !readsCanvas(saved));
  assert.ok(!readsCanvas({ ...read, arguments: { ...read.arguments, edits: [{ op: 'delete', find: 'a' }] } }), 'a change is not a read');
  assert.ok(!readsCanvas({ ...read, arguments: { read: {}, content: 'x' } }));
});
