import assert from 'node:assert/strict';
import test from 'node:test';
import pt from '../../../../src-tauri/i18n/pt.json';
import { daysAgo, greeting, nextRunLabel, timeLabel } from './clock';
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

test('the next run in words: today, tomorrow, the weekday, then the date', () => {
  const now = new Date(2026, 11, 17, 10, 0); // a Thursday
  const t = (d: Date) => timeLabel(d);
  const today = new Date(2026, 11, 17, 18, 0);
  const tomorrow = new Date(2026, 11, 18, 9, 0);
  const monday = new Date(2026, 11, 21, 9, 0);
  const later = new Date(2026, 11, 28, 9, 0);
  assert.equal(nextRunLabel(today, now), `Today at ${t(today)}`);
  assert.equal(nextRunLabel(tomorrow.toISOString(), now), `Tomorrow at ${t(tomorrow)}`);
  assert.equal(nextRunLabel(monday, now), `Monday at ${t(monday)}`);
  assert.match(nextRunLabel(later, now), /^On .+ at /);
  load(pt as Record<string, string>, 'pt');
  assert.equal(translate(nextRunLabel(tomorrow, now)), `Amanhã às ${t(tomorrow)}`);
  assert.equal(translate(nextRunLabel(monday, now)), `Segunda-feira às ${t(monday)}`);
  assert.equal(translate(nextRunLabel(today, now)), `Hoje às ${t(today)}`);
});
