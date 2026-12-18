/** The routines Agendado suggests, per place (audit M7). */
import assert from 'node:assert/strict';
import test from 'node:test';
import { routineSuggestions } from './routine-suggestions';

test('a personal profile gets everyday routines, not AI news', () => {
  const titles = routineSuggestions('personal').map((s) => s.title);
  assert.deepEqual(titles, ['Morning summary', 'Bills and deadlines this week', 'Plan the week', 'Local weather', 'Something to read']);
  assert.ok(!titles.some((t) => /\bAI\b/.test(t)));
});

test('with no place chosen, the personal routines; work and study have their own', () => {
  assert.deepEqual(routineSuggestions(''), routineSuggestions('personal'));
  assert.ok(routineSuggestions('work').some((s) => s.title === 'Weekly AI industry news summary'));
  assert.ok(routineSuggestions('study').some((s) => s.title === 'Review what I learned'));
  assert.notEqual(JSON.stringify(routineSuggestions('study')), JSON.stringify(routineSuggestions('personal')));
});

test('a routine the person already made is not suggested again, in English or in their language', () => {
  const pt = (text: string) => (text === 'Local weather' ? 'Meteorologia local' : text);
  const left = routineSuggestions('personal', ['Morning summary', 'Meteorologia local'], pt).map((s) => s.title);
  assert.ok(!left.includes('Morning summary'));
  assert.ok(!left.includes('Local weather'));
  assert.equal(left.length, 3);
});

test('every suggestion runs at a valid time, on valid days', () => {
  for (const place of ['personal', 'work', 'study'] as const) {
    for (const s of routineSuggestions(place)) {
      const f = s.frequency;
      if (f.kind !== 'daily' && f.kind !== 'weekly') assert.fail(s.title);
      assert.match(f.time, /^([01]\d|2[0-3]):[0-5]\d$/);
      if (f.kind === 'weekly') assert.ok(f.days.length > 0 && f.days.every((d) => d >= 0 && d <= 6));
    }
  }
});
