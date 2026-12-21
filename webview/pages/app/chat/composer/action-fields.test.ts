import assert from 'node:assert/strict';
import test from 'node:test';
import { eventFile } from '../../../../shared/calendar-event';
import { codeFields, routineFields, matchName, noteFields, noteTitle, queryOf, scheduleFields } from './action-fields';

const now = new Date(2026, 11, 31, 16);
test('a note keeps its Markdown independently of the suggested vault filename', () => {
  const body = 'Dia/noite: ideias?\n- **Lua**\n- Sol';
  assert.deepEqual(noteFields(`cria uma nota sobre ${body}`), { name: 'Dia noite  ideias', body });
  const long = '🌙'.repeat(90);
  assert.deepEqual(noteFields(`create a note: ${long}`), { name: '🌙'.repeat(60), body: long });
});
test('reminders and meetings use local dates and clocks in five languages', () => {
  for (const text of ['remind me tomorrow at 9', 'lembra-me amanhã às 9', 'recuérdame mañana a las 9', 'rappelle-moi demain à 9h', 'erinnere mich morgen um 9 Uhr']) {
    assert.deepEqual(scheduleFields(text, now), { title: '', date: '2027-01-01', time: '09:00' });
  }
  assert.deepEqual(scheduleFields('book a meeting with Ana on Friday at 2pm', now), { title: 'meeting with Ana', date: '2027-01-01', time: '14:00' });
  assert.deepEqual(scheduleFields('lembra-me de pagar na sexta-feira às 18h15', now), { title: 'pagar', date: '2027-01-01', time: '18:15' });
  assert.equal(scheduleFields('remind me at 12am', now).time, '00:00');
  assert.equal(scheduleFields('remind me at 12pm', now).time, '12:00');
  assert.equal(scheduleFields('remind me at 24:80', now).time, '09:00');
});
test('slots preserve names and decline ambiguous targets', () => {
  assert.equal(queryOf('search my chats and notes for Book A'), 'Book A');
  assert.equal(queryOf('pesquisa nas conversas e notas por chá'), 'chá');
  assert.equal(noteTitle('cria uma nota sobre Música'), 'Música');
  assert.equal(
    matchName('open project Blue Sky', ['Blue', 'Blue Sky'], (s) => s),
    'Blue Sky'
  );
  assert.equal(
    matchName('open project abc', ['Abc', 'abc'], (s) => s),
    undefined
  );
  assert.equal(
    matchName('open project abc', ['ab'], (s) => s),
    undefined
  );
});
test('event export escapes untrusted calendar text', () => {
  const data = eventFile('Review, agenda;\nATTENDEE:abc', '2027-01-01', '14:00');
  assert.ok(data.includes('DTSTART:20270101T140000\r\n'));
  assert.ok(data.includes('SUMMARY:Review\\, agenda\\;\\nATTENDEE:abc\r\n'));
});

test('daily routines, explicit dates, code folders and queries retain the requested fields', () => {
  assert.deepEqual(routineFields('remind me every day at 9 to read', now), { title: 'read', prompt: 'read', frequency: { kind: 'daily', time: '09:00' } });
  assert.equal(scheduleFields('remind me on 2027-03-12 at 7pm', now).date, '2027-03-12');
  assert.deepEqual(codeFields('start a Code task in folder My App: fix tests'), { folder: 'My App', task: 'fix tests' });
  assert.equal(queryOf('find invoices in notes'), 'invoices');
});
