import assert from 'node:assert/strict';
import test from 'node:test';
import pt from '../../../../src-tauri/i18n/pt.json';
import { daysAgo, greeting } from './clock';
import { load, translate } from './i18n';

const at = (hour: number) => new Date(2026, 11, 16, hour, 0);

test('the greeting is a whole sentence for each part of the day', () => {
  assert.equal(greeting('Ana', at(9)), 'Good morning, Ana. Ready when you are');
  assert.equal(greeting('', at(14)), 'Good afternoon. Ready when you are');
  assert.equal(greeting('Ana', at(21)), 'Good evening, Ana. Ready when you are');
  assert.equal(greeting('', at(3)), 'Good evening. Ready when you are');
});

test('days ago, by calendar day', () => {
  const now = at(10);
  assert.equal(daysAgo(new Date(2026, 11, 16, 1, 0), now), 'Today');
  assert.equal(daysAgo(new Date(2026, 11, 15, 23, 0), now), 'Yesterday');
  assert.equal(daysAgo(new Date(2026, 11, 12, 12, 0), now), '4 days ago');
});

test('clock sentences in Portuguese', () => {
  load(pt as Record<string, string>, 'pt');
  assert.equal(translate(greeting('Ana', at(9))), 'Bom dia, Ana. Pronto quando quiseres');
  assert.equal(translate(daysAgo(new Date(2026, 11, 15, 12), at(10))), 'Ontem');
  assert.equal(translate(daysAgo(new Date(2026, 11, 12, 12), at(10))), 'há 4 dias');
});
