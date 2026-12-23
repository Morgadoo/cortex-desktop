// biome-ignore-all lint/suspicious/noTemplateCurlyInString: the samples are source code with template literals in it.
import assert from 'node:assert/strict';
import test from 'node:test';
// The rule `npm run check:i18n` applies to the page's source (scripts/i18n-source.mjs).
import { catalogText, concatenations, literals } from '../../../../scripts/i18n-source.mjs';

const rules = (src: string) => concatenations(src).map((f) => f.rule);

test('sentences built from pieces are flagged, by rule', () => {
  assert.deepEqual(rules("label.textContent = 'Updated ' + time + ' ago';"), ['plus']);
  assert.deepEqual(rules("text += 'Saved to your library';"), ['plus']);
  assert.deepEqual(rules("h('span', {}, `${n} tool${n === 1 ? '' : 's'}`);"), ['suffix']);
  assert.deepEqual(rules("h('span', {}, n === 1 ? '1 change' : `${n} changes`);"), ['count']);
  assert.deepEqual(rules("toast(`Deleted ${n} ${n === 1 ? 'exchange' : 'exchanges'}.`);"), ['count', 'piece']);
  assert.deepEqual(rules("h('p', {}, `Each one has a ${dark ? 'light' : 'dark'} version that follows the theme.`);"), ['piece']);
  assert.deepEqual(rules("h('h1', {}, 'Ready for a session in ', button, '?');"), ['split']);
  assert.deepEqual(rules("h('summary', {}, h('strong', {}, 'Summary'), ` replaces messages 1–${n}`);"), ['split']);
});

test('whole sentences, plural() and code pass', () => {
  assert.deepEqual(rules("h('span', {}, `Updated ${time} ago`);"), []);
  assert.deepEqual(rules("h('span', {}, plural(n, { one: '{0} tool', other: '{0} tools' }));"), []);
  assert.deepEqual(rules("h('p', {}, dark ? 'Each one has a light version.' : 'Each one has a dark version.');"), []);
  // A default for a missing value, a list of values, class names and separators are not sentences built from pieces.
  assert.deepEqual(rules("toast(`Forwarded to ${name ?? 'the agent'}.`);"), []);
  assert.deepEqual(rules("h('div', { class: 'row ' + extra }, `${a} · ${b}`);"), []);
  assert.deepEqual(rules("h('span', {}, icon('search', 14), ' Searching your things…');"), []);
  assert.deepEqual(rules("const sep = ' · ' + rest;"), []);
});

test('an exemption needs a reason', () => {
  const line = "text += 'Saved to your library';";
  assert.deepEqual(rules(`// i18n-ok:\n${line}`), ['plus']);
  assert.deepEqual(rules(`// i18n-ok: sent to the model, not shown\n${line}`), []);
  assert.deepEqual(rules(`${line} // i18n-ok: sent to the model, not shown`), []);
});

test('a text written after a fallback is interface text, and a union type is not', () => {
  const listed = (src: string) => literals(src).flatMap((l) => catalogText(l));
  assert.deepEqual(listed("h('span', {}, folder || 'No folder chosen');"), ['No folder chosen']);
  assert.deepEqual(listed("type Kind = 'Some kind' | 'Other kind';"), []);
});
