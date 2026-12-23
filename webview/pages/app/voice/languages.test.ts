import assert from 'node:assert/strict';
import test from 'node:test';
import { spokenLanguages } from './languages';

// The names come from the system, and the Node of the tests may have none.
const NAMES: Record<string, string> = { pt: 'Português', en: 'Inglês', de: 'Alemão', zh: 'Chinês', af: 'Africâner' };
const list = (current: string, language: string) => spokenLanguages(current, language, (code) => NAMES[code] ?? `~${code}`);

test('dictation languages are names, the likely ones first and the others in order', () => {
  const all = list('', 'pt');
  assert.deepEqual(all.slice(0, 2), [
    ['pt', 'Português'],
    ['en', 'Inglês'],
  ]);
  const names = all.slice(2).map(([, name]) => name);
  assert.deepEqual(
    names,
    [...names].sort((a, b) => a.localeCompare(b, 'pt'))
  );
  assert.ok(names.indexOf('Alemão') < names.indexOf('Chinês'), 'by name, not by code');
  assert.equal(new Set(all.map(([code]) => code)).size, all.length, 'no language twice');
  assert.equal(list('', 'en')[0]![0], 'en');
});

test('a code written by hand before stays a choice', () => {
  const codes = list('jw', 'en').map(([code]) => code);
  assert.ok(codes.includes('jw'));
  assert.equal(list('pt', 'en').filter(([code]) => code === 'pt').length, 1);
  // Whatever the system calls it, a language always has something to show.
  assert.ok(spokenLanguages('jw', 'pt').every(([, name]) => name.length > 1));
});
