/** Settings model selection and catalogue behaviour. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { catalogueGroups, modelIds, toggleModel } from './model-choices';
import { percent } from '../ui/download-ring';

test('download rings distinguish an unknown total and stay within the progress range', () => {
  assert.equal(percent(0, 0), null);
  assert.equal(percent(1, 3), 33);
  assert.equal(percent(11, 10), 100);
  assert.equal(percent(-1, 10), 0);
});

test('checking and unchecking gateway models preserves manual IDs and order', () => {
  const first = toggleModel(' manual, manual, ', 'vendor/one', true);
  const both = toggleModel(first, 'two:8b', true);
  assert.deepEqual(modelIds(toggleModel(both, 'vendor/one', true)), ['manual', 'vendor/one', 'two:8b']);
  assert.deepEqual(modelIds(toggleModel(both, 'vendor/one', false)), ['manual', 'two:8b']);
});

test('recommendations appear once and search finds models across categories', () => {
  const base = { installed: false, downloading: false, sizeMb: 1, note: 'Offline', kind: 'speech' as const };
  const models = [
    { ...base, id: 'a', name: 'Whisper Small' },
    { ...base, id: 'b', name: 'Whisper Turbo' },
  ];
  const groups = catalogueGroups(models, new Set(['b']), ' WHISPER ');
  assert.deepEqual(groups.get('recommended'), [models[1]]);
  assert.deepEqual(groups.get('speech'), [models[0]]);
  assert.equal(catalogueGroups(models, new Set(), 'unknown').size, 0);
});
