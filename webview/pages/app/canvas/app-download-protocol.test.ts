import assert from 'node:assert/strict';
import test from 'node:test';
import { DownloadGate, downloadOf } from './app-download-protocol';

test('only a name and bytes are a download', () => {
  const bytes = new ArrayBuffer(2);
  assert.deepEqual(downloadOf({ name: 'a.csv', bytes, id: 'x' }), { name: 'a.csv', bytes });
  for (const other of [null, { name: 'a' }, { name: 1, bytes }, { name: 'a', bytes: 'text' }]) assert.equal(downloadOf(other), null);
});

test('each dialog needs a click of its own, one at a time', () => {
  let active = false;
  const gate = new DownloadGate(() => active);
  const waiting: (() => void)[] = [];
  const later = (check: () => void) => void waiting.push(check);
  assert.equal(gate.take(), false, 'no click, no dialog');
  active = true;
  assert.equal(gate.take(), true);
  assert.equal(gate.take(), false, 'one at a time');
  gate.done(later);
  assert.equal(gate.take(), false, 'the same click opens no other');
  active = false;
  waiting.shift()!();
  active = true;
  assert.equal(gate.take(), true, 'a new click does');
});
