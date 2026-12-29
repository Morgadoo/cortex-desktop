import assert from 'node:assert/strict';
import test from 'node:test';
import de from '../../../../src-tauri/i18n/de.json';
import fr from '../../../../src-tauri/i18n/fr.json';
import pt from '../../../../src-tauri/i18n/pt.json';
import { dateLabel, daysAgo, greeting, nextRunLabel, sentLabel, timeLabel, weeklyLabel } from './clock';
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

test('a weekly schedule in words: one day, the working week, every day, or the short names', () => {
  assert.equal(weeklyLabel([0], '05:30'), 'Every Monday at 05:30');
  assert.equal(weeklyLabel([6], '10:00'), 'Every Sunday at 10:00');
  assert.equal(weeklyLabel([4, 0, 1, 2, 3], '08:00'), 'Every weekday at 08:00');
  assert.equal(weeklyLabel([0, 1, 2, 3, 4, 5, 6], '08:00'), 'Every day at 08:00');
  assert.equal(weeklyLabel([3, 0], '09:00'), 'Weekly on Mon, Thu at 09:00');
});

test('weekly schedules in Portuguese: the article, the plural and lower case', () => {
  load(pt as Record<string, string>, 'pt');
  assert.equal(translate(weeklyLabel([0], '05:30')), 'Todas as segundas-feiras às 05:30');
  assert.equal(translate(weeklyLabel([4], '10:10')), 'Todas as sextas-feiras às 10:10');
  assert.equal(translate(weeklyLabel([5], '10:00')), 'Todos os sábados às 10:00');
  assert.equal(translate(weeklyLabel([6], '10:00')), 'Todos os domingos às 10:00');
  assert.equal(translate(weeklyLabel([0, 1, 2, 3, 4], '08:00')), 'Todos os dias úteis às 08:00');
  const shown = (t: string) => (translate(t) ?? t).toLocaleLowerCase('pt');
  assert.equal(translate(weeklyLabel([0, 3], '09:00', shown)), 'Todas as semanas, seg, qui, às 09:00');
});

test('weekly schedules in French and German', () => {
  load(fr as Record<string, string>, 'fr');
  assert.equal(translate(weeklyLabel([0], '05:30')), 'Tous les lundis à 05:30');
  assert.equal(translate(weeklyLabel([6], '10:00')), 'Tous les dimanches à 10:00');
  load(de as Record<string, string>, 'de');
  assert.equal(translate(weeklyLabel([0], '05:30')), 'Jeden Montag um 05:30');
});

test('a day is written as the interface language writes dates, never as ISO', () => {
  assert.equal(dateLabel('2026-12-17', 'en'), '12/17/2026');
  assert.equal(dateLabel('2026-12-17T23:30:00Z', 'en'), '12/17/2026', 'the day of a timestamp, not shifted');
  assert.equal(dateLabel('yesterday', 'pt'), 'yesterday', 'not a date: as it came');
  // The window's engine has every locale; a Node built with English only skips these.
  const has = (locale: string) => Intl.DateTimeFormat.supportedLocalesOf([locale]).length > 0;
  if (has('pt-PT')) assert.equal(dateLabel('2026-12-17', 'pt'), '17/12/2026');
  if (has('de')) assert.equal(dateLabel('2026-12-17', 'de'), '17.12.2026');
  if (has('fr')) assert.equal(dateLabel('2026-12-17', 'fr'), '17/12/2026');
  if (has('ar')) assert.notEqual(dateLabel('2026-12-17', 'ar'), '2026-12-17');
});

test('a message from an earlier day says which day it was', () => {
  const now = at(10);
  assert.equal(sentLabel(at(9), now), timeLabel(at(9)));
  const earlier = sentLabel(new Date(2026, 11, 12, 9, 0), now);
  assert.match(earlier, /12/);
  assert.ok(earlier.endsWith(timeLabel(at(9))));
  assert.match(sentLabel(new Date(2025, 0, 3, 9, 0), now), /2025/);
  assert.equal(sentLabel(null, now), '');
});
