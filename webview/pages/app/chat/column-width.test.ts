import assert from 'node:assert/strict';
import test from 'node:test';
import { columnWidth, readWidth } from './column-width';
import { textPref } from '../core/prefs';

test('the column width is read back as stored, normal by default', () => {
  assert.equal(readWidth(null), 'normal');
  assert.equal(readWidth('full'), 'full');
  assert.equal(readWidth('wide'), 'normal', 'an unknown value is the normal column');
});

test('the chosen width is remembered', () => {
  const store = new Map<string, string>();
  const g = globalThis as { localStorage?: unknown };
  const before = g.localStorage;
  g.localStorage = { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v), removeItem: (k: string) => void store.delete(k) };
  try {
    assert.equal(columnWidth(), 'normal', 'normal until chosen');
    textPref('cortex.columnWidth').set('full');
    assert.equal(store.get('cortex.columnWidth'), 'full', 'kept on the device');
    assert.equal(columnWidth(), 'full');
  } finally {
    g.localStorage = before;
  }
});
