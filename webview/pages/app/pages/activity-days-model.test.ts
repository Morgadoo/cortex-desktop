import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import type { ActivityMonth } from '../core/generated/ipc';
import { MonthReader, intensity, moveDay, total, weekStart } from './activity-days-model';

const day = '2024-03-31';
const month: ActivityMonth = { day, today: day, since: '2024-01-01', items: [], days: {}, more: false, incomplete: false };

test('calendar keys clamp to the available range and handle leap days and RTL', () => {
  const move = (key: string, rtl = false) => moveDay(day, key, month.since!, day, rtl);
  assert.equal(move('PageUp'), '2024-02-29');
  assert.equal(move('ArrowUp'), '2024-03-24');
  assert.equal(move('ArrowRight'), day);
  assert.equal(move('ArrowRight', true), '2024-03-30');
  assert.equal(move('Enter'), null);
  assert.equal(moveDay('2024-01-02', 'PageUp', month.since!, day), month.since);
  assert.equal(weekStart('de'), 1);
  assert.equal(weekStart('en-US'), 0);
  assert.deepEqual([0, 1, 2, 3, 5, 6].map(intensity), [0, 1, 1, 2, 2, 3]);
  assert.equal(total({ chats: 2, tasks: 3, merges: 1, runs: 4 }), 10);
});

test('one initial local read, stale project results and cancelled reads cannot replace a quiet day', async () => {
  let release!: (data: ActivityMonth) => void;
  const calls: unknown[] = [];
  const reader = new MonthReader(async (...args) => {
    calls.push(args);
    if (!args[1])
      return new Promise<ActivityMonth>((resolve) => {
        release = resolve;
      });
    return month;
  });
  const pending = reader.load(null, null);
  assert.equal(reader.status, 'loading');
  assert.equal(await reader.load(null, null), false);
  assert.deepEqual(calls, [[null, null, 0]]);
  await reader.load(day, 'p');
  release({ ...month, since: null });
  assert.equal(await pending, false);
  assert.equal(reader.status, 'quiet');
  const gone = reader.load(day, null, 25);
  reader.cancel();
  release(month);
  assert.equal(await gone, false);
  assert.equal(reader.data, null);
});

test('unavailable history can be retried and differs from a new index', async () => {
  let failed = false;
  const reader = new MonthReader(async () => {
    if (!failed) {
      failed = true;
      throw Error();
    }
    return { ...month, since: null };
  });
  await reader.load(null, null);
  assert.equal(reader.status, 'error');
  await reader.load(null, null);
  assert.equal(reader.status, 'empty');
});

test('seven columns contain only weekday headings and dates; details follow the grid', () => {
  assert.equal(weekStart('pt'), 1);
  assert.equal(weekStart('pt-PT'), 1);
  const page = readFileSync('webview/pages/app/pages/activity-days.ts', 'utf8');
  assert.match(page, /class: 'day-layout' }, grid, hint, details/);
  assert.doesNotMatch(page, /grid\.append\([^;]*details/);
  assert.match(readFileSync('webview/styles/app/pages/activity-days.css', 'utf8'), /\.day-grid \{[^}]*repeat\(7,/);
});
