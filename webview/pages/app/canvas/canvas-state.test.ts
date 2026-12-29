import assert from 'node:assert/strict';
import test from 'node:test';
import type { Part } from '../core/api';
import { canvasIssue, canvasSaved, canvasStandsAlone, canvasTitle, madeInTurn, stepTool, undone } from './canvas-state';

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
  const does = (arguments_: Record<string, unknown>) => stepTool({ ...part, arguments: arguments_ });
  assert.equal(does({ id: 'a', read: { find: 'total' }, edits: [] }), 'canvas_read');
  assert.equal(does({ id: 'a', try: [] }), 'canvas_try');
  assert.equal(does({ id: 'a', try: [], read: {}, edits: [{ op: 'delete', find: 'a' }] }), 'canvas', 'a change is neither');
  assert.equal(does({ read: {}, content: 'x' }), 'canvas');
  const tried: Part = { ...part, arguments: { id: 'existing', try: [] }, output: 'No errors.' };
  assert.deepEqual(alone([failed, tried]), [true, false], 'a trial is not the save the failed one waits for');
});

test('what the turn made itself is not put up for review', () => {
  const saved = (version: number, id = 'existing'): Part => ({ ...part, output: JSON.stringify({ id, version }) });
  assert.equal(madeInTurn([saved(1), saved(2)], 'existing'), true);
  assert.equal(madeInTurn([saved(4)], 'existing'), false, 'the person already had it');
  assert.equal(madeInTurn([saved(1, 'other'), saved(2)], 'existing'), false);
  assert.equal(madeInTurn([part, { kind: 'text', text: 'Hello.' }], 'existing'), false);
});

test('a version is undone when a later one brings back what came before it', () => {
  const versions = ['one', 'two', 'three', 'one'].map((content) => ({ content }));
  assert.deepEqual(
    [1, 2, 3, 4].map((n) => undone(versions, n)),
    [false, true, true, false]
  );
  assert.equal(undone(versions.slice(0, 3), 2), false, 'a later change keeps it');
});

test('the saved canvas says what a call wrote, not the arguments a model left out', () => {
  const output = JSON.stringify({ id: 'existing', version: 2, kind: 'app', title: 'Budget' });
  const rewrite = { ...part, arguments: { id: 'existing', content: '<p>' } };
  assert.deepEqual(canvasSaved({ ...rewrite, output }), { kind: 'app', title: 'Budget', language: '' });
  // A wrong kind in the arguments changes nothing either.
  assert.equal(canvasSaved({ ...rewrite, arguments: { id: 'existing', kind: 'document' }, output }).kind, 'app');
  assert.equal(canvasSaved(rewrite).kind, null, 'not known until it is saved');
  assert.equal(canvasSaved({ ...rewrite, arguments: { content: 'x' } }).kind, 'document');
  assert.equal(canvasSaved({ ...rewrite, arguments: { id: 'existing', files: [] } }).kind, 'app');
  assert.equal(canvasSaved({ ...rewrite, output: 'Missing canvas content.' }).kind, null);
  assert.equal(canvasSaved({ ...rewrite, output: JSON.stringify({ kind: 'code', language: 'python' }) }).language, 'python');
});
