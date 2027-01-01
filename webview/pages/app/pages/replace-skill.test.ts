/** The question about an imported skill says where the new one comes from, as it was given. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { all, byTag, installFakeDom } from '../../../testing/fake-dom';
import pt from '../../../../src-tauri/i18n/pt.json';
import { load } from '../core/i18n';
import { replaceLines } from './replace-skill';

installFakeDom();
const found = (from: string, name = 'weekly-report') => ({ kind: 'exists' as const, id: '1', name, keptAs: `${name}-old`, from });
const nodes = (from: string, name?: string) =>
  replaceLines(found(from, name))
    .flat()
    .filter((n) => typeof n !== 'string');
const text = (from: string) =>
  replaceLines(found(from))
    .flat()
    .map((n) => (typeof n === 'string' ? n : n.textContent))
    .join('');

test('two files with one name are told apart', () => {
  const [a, b] = ['/home/ana/a/SKILL.md', 'https://example.org/b/SKILL.md'];
  assert.match(text(a!), /comes from \/home\/ana\/a\/SKILL\.md/);
  assert.match(text(b!), /comes from https:\/\/example\.org\/b\/SKILL\.md/);
});

test('names and places from outside are text, never translated, and the place reads left to right', () => {
  const from = '/home/ana/<img src=x>/SKILL.md';
  const made = all(nodes(from));
  assert.ok(made.every((el) => el.tagName === 'bdi' && el.classList.contains('no-translate')));
  assert.equal(made[0]!.textContent, from);
  assert.equal(made[0]!.attributes.get('dir'), 'ltr');
  // A name that is also a word of the interface stays as it is.
  load({ ...pt, review: 'rever' }, 'pt');
  assert.deepEqual(
    byTag(nodes(from, 'review'), 'bdi').map((el) => el.textContent),
    [from, 'review', 'review-old']
  );
  load({}, 'en');
});

test('a long address is cut in the middle, and its tooltip has all of it', () => {
  const from = `https://example.org/${'a'.repeat(5000)}/SKILL.md`;
  const [el] = all(nodes(from));
  assert.equal([...el!.textContent].length, 160);
  assert.match(el!.textContent, /^https:\/\/example\.org\/a+…a+\/SKILL\.md$/);
  assert.equal(el!.attributes.get('title'), from);
});
