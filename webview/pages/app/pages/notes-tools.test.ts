/** Vault compatibility checks using local wall time and original source bytes. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { sourcePatch } from './notes-editor';
import { dailyPath, dailyTemplate, expandTemplate, momentFormat, outline, properties, propertyEdit, tagGroups, templatePaths } from './notes-tools';

test('template choices respect folder boundaries and daily paths accept optional extensions', () => {
  const paths = ['Templates/Day.md', 'Templates/Sub/Task.md', 'Templates2/Other.md', 'Work.md'];
  assert.deepEqual(templatePaths(paths, 'Templates/'), paths.slice(0, 2));
  assert.deepEqual(templatePaths(paths), []);
  assert.equal(dailyTemplate(paths, 'Day', 'Templates'), paths[0]);
  assert.equal(dailyTemplate(paths, 'Templates/Day.md', 'Templates'), paths[0]);
});

test('daily paths follow Moment tokens including Sunday weeks and ordinals', () => {
  const now = new Date(2026, 0, 3, 7, 9);
  assert.equal(dailyPath({}, now), '2026-01-03.md');
  assert.equal(dailyPath({ folder: 'Log/', format: 'YYYY/MM/DD ddd dddd MMM MMMM Do [W]ww' }, now), 'Log/2026/01/03 Sat Saturday Jan January 3rd W01.md');
  assert.equal(momentFormat('ww Do', new Date(2026, 0, 4)), '02 4th');
  assert.equal(momentFormat('ww Do', new Date(2026, 11, 31)), '01 31st');
  assert.deepEqual(
    [11, 12, 13, 22].map((d) => momentFormat('Do', new Date(2026, 0, d))),
    ['11th', '12th', '13th', '22nd']
  );
  assert.equal(expandTemplate('{{title}} {{date}} {{time}} {{title}}', 'Log/Day.md', { dateFormat: 'DD/MM/YYYY' }, now), 'Day 03/01/2026 07:09 Day');
});

test('a checkbox edits exactly one YAML line and preserves mixed endings, comments and BOM', () => {
  const original = '\uFEFF---\r\nname: ação\nfinished:   false # keep\r\nother: {x: false}\r\n---\nfalse';
  const text = original.replace(/\r\n/g, '\n');
  const fields = properties(text, { finished: 'checkbox' });
  assert.ok(fields[1]);
  assert.equal(fields[1].kind, 'checkbox');
  const { from, to, insert } = propertyEdit(fields[1], 'true');
  const patch = sourcePatch(original, text.slice(0, from) + insert + text.slice(to));
  assert.ok(patch);
  const encoder = new TextEncoder();
  const bytes = encoder.encode(original);
  assert.deepEqual([...bytes.slice(0, patch.start), ...encoder.encode(patch.text), ...bytes.slice(patch.end)], [...encoder.encode(original.replace('false', 'true'))]);
});

test('typed scalar and block list edits round-trip without rewriting neighbors', () => {
  let text = '---\na:\nb: 1\nc:\n  - one\n  - two\nd: 2026-01-01\n---\n# H';
  const types = { a: 'text', b: 'number', c: 'multitext', d: 'date' };
  const values = ['x: #', '2.3', 'x,y\nz', '2026-02-01'];
  for (const [i, v] of values.entries()) {
    const field = properties(text, types)[i];
    assert.ok(field);
    const { from, to, insert } = propertyEdit(field, v);
    text = text.slice(0, from) + insert + text.slice(to);
  }
  assert.deepEqual(
    properties(text, types).map((f) => f.value),
    values
  );
  assert.deepEqual(properties('---\na: [\n---\n', {}), []);
});

test('outline skips metadata and code; parent tag counts distinct notes', () => {
  const text = '---\na: b\n---\n# One\n```\n# skip\n```\nTwo\n===';
  assert.deepEqual(outline(text), [
    { label: 'One', pos: text.indexOf('#') },
    { label: 'Two', pos: text.indexOf('Two') },
  ]);
  const groups = tagGroups({ 'x/y': ['a', 'b'], 'x/z': ['a'], x: ['c'] });
  assert.deepEqual([...(groups.get('x') ?? [])], ['a', 'b', 'c']);
});
