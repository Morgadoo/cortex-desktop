import assert from 'node:assert/strict';
import test from 'node:test';
import { chunks, perfCorpus, SECTION } from './perf-corpus';

test('the corpus is deterministic and exactly the requested length', () => {
  for (const n of [0, 1, 1999, 2000, 2001, 20_000, 33_333]) {
    const text = perfCorpus(n);
    assert.equal(text.length, n);
    assert.equal(perfCorpus(n), text);
  }
  // A longer corpus starts with the shorter one, so lengths compare like for like.
  assert.ok(perfCorpus(20_000).startsWith(perfCorpus(5_000)));
  assert.deepEqual(chunks('abcdefg', 3), ['abc', 'def', 'g']);
  assert.equal(chunks(perfCorpus(20_000), 20).length, 1000);
});

test('the corpus contains every block kind', () => {
  const text = perfCorpus(20_000);
  const sections = text.length / SECTION;
  const count = (re: RegExp) => (text.match(re) ?? []).length;
  assert.equal(count(/^## /gm), sections, 'a heading per section');
  assert.equal(count(/^### /gm), sections);
  assert.equal(count(/^- /gm), 3 * sections, 'a list');
  assert.equal(count(/^\|---\|/gm), sections, 'a table');
  assert.equal(count(/^```ts$/gm), sections, 'two fenced code blocks');
  assert.equal(count(/^```python$/gm), sections);
  assert.equal(count(/\$e\^\{i\\pi\}/g), sections, 'an inline formula');
  assert.ok(count(/\n\n/g) > 8 * sections, 'paragraphs');
});
