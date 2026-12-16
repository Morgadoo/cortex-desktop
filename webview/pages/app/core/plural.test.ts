import assert from 'node:assert/strict';
import test from 'node:test';
import { countOf, parsePlural, plural, pluralBranch, pluralCategory } from './plural';

const TOOLS = { one: '{0} tool', other: '{0} tools' };

test('plural picks the English sentence and fills the count', () => {
  assert.equal(plural(0, TOOLS), '0 tools');
  assert.equal(plural(1, TOOLS), '1 tool');
  assert.equal(plural(2, TOOLS), '2 tools');
  assert.equal(plural(1234, TOOLS), '1,234 tools');
  assert.equal(plural(3, { one: '{0} file in {1}', other: '{0} files in {1}' }, 'docs'), '3 files in docs');
  assert.equal(plural(1, { one: 'Opened once', other: 'Opened {0} times' }), 'Opened once');
});

test('plural categories for English, Portuguese and Arabic', () => {
  const at = [0, 1, 2, 5, 11, 100];
  assert.deepEqual(
    at.map((n) => pluralCategory('', n)),
    ['other', 'one', 'other', 'other', 'other', 'other']
  );
  assert.deepEqual(
    at.map((n) => pluralCategory('pt', n)),
    ['other', 'one', 'other', 'other', 'other', 'other'],
    'European Portuguese: 0 is plural'
  );
  assert.deepEqual(
    at.map((n) => pluralCategory('ar', n)),
    ['zero', 'one', 'two', 'few', 'many', 'other']
  );
});

test('a plural expression is read and its branch chosen by language', () => {
  const pt = parsePlural('{0, plural, one {# ferramenta} many {# de ferramentas} other {# ferramentas}}')!;
  assert.equal(pt.slot, 0);
  assert.deepEqual(
    [0, 1, 2, 5, 11, 100].map((n) => pluralBranch('pt', n, pt)),
    ['# ferramentas', '# ferramenta', '# ferramentas', '# ferramentas', '# ferramentas', '# ferramentas']
  );
  const ar = parsePlural('{0, plural, zero {لا أدوات} one {أداة واحدة} two {أداتان} few {# أدوات} many {# أداة} other {# أداة}}')!;
  assert.deepEqual(
    [0, 1, 2, 5, 11, 100].map((n) => pluralBranch('ar', n, ar)),
    ['لا أدوات', 'أداة واحدة', 'أداتان', '# أدوات', '# أداة', '# أداة']
  );
  // A missing form falls back to "other"; nested slots survive.
  const short = parsePlural('{1, plural, one {{0}: # ficheiro} other {{0}: # ficheiros}}')!;
  assert.equal(short.slot, 1);
  assert.equal(pluralBranch('ar', 2, short), '{0}: # ficheiros');
});

test('what is not a plural expression is refused', () => {
  assert.equal(parsePlural('{0} ferramentas'), null);
  assert.equal(parsePlural('{0, plural, one {# x}}'), null, 'other is required');
  assert.equal(parsePlural('{0, plural, one {# x} other {# xs}'), null, 'unbalanced');
  assert.equal(parsePlural('{0, plural, lots {# x} other {# xs}}'), null, 'unknown form');
});

test('a captured count is read back', () => {
  assert.equal(countOf('12'), 12);
  assert.equal(countOf('1,234'), 1234);
  assert.ok(Number.isNaN(countOf('Search')));
});
