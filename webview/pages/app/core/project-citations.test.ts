/** Project links are exact even after edits, reordering or a move to a different project. */
import test from 'node:test';
import assert from 'node:assert/strict';
import type { Part } from './api';
import { citationFor, citedSection, hasDecision, verifySection } from './project-citations';

const search: Part = {
  kind: 'tool',
  name: 'search_project',
  callId: '1',
  arguments: {},
  isError: false,
  output: JSON.stringify({
    projectId: 'p',
    results: [
      { kind: 'notebook', title: 'Estadia', text: '…em Alfama' },
      { kind: 'decision', id: 'd0000001' },
    ],
  }),
};

test('a citation identifies one decision, never its replacement or a prefix', () => {
  const rows = [
    { id: 'd0000001', status: 'superseded' },
    { id: 'd0000002', status: 'active' },
  ] as const;
  assert.ok(hasDecision(rows, 'd0000001'));
  assert.ok(hasDecision(rows, 'd0000002'));
  assert.ok(!hasDecision(rows.slice(1), 'd0000001'));
  assert.ok(!hasDecision(rows, 'd000000'));
  assert.ok(!hasDecision([{ ...rows[0], status: 'withdrawn' }], 'd0000001'));
  assert.equal(citationFor('other', 'decisions', 'd0000001', [search]), null);
});

test('the exact notebook section follows reordering and ignores fenced examples', () => {
  const target = citationFor('p', 'notebook', 'Estadia', [search])!;
  const first = '## Estadia\r\nFicamos em Alfama\r\n';
  const other = '## Estadia anterior\n```\n## Estadia\n```\n';
  assert.deepEqual(citedSection(first + other, target), { index: 0, count: 2, body: 'Ficamos em Alfama' });
  assert.deepEqual(citedSection(other + first, target), { index: 1, count: 2, body: 'Ficamos em Alfama' });
  assert.equal(citedSection(other, target), null);
  assert.equal(citedSection(first + first, target), null);
  assert.equal(citedSection(first.replace('Alfama', 'Graça'), target), null);
  assert.equal(citationFor('other', 'notebook', 'Estadia', [search]), null);
  assert.ok(citedSection(first, citationFor('p', 'notebook', 'Estadia', [])!));
});

test('a reused heading cannot redirect a prompt citation, even during navigation', async () => {
  const target = citationFor('p', 'notebook', 'Stay', [])!;
  const versions = ['2026-01-01', '2026-01-03'].map((at, i) => ({ number: i + 1, at, message: null, byCortex: true }));
  const note = { versions, markdown: '## Stay\nAlfama', updatedAt: '2026-01-03', yours: [] };
  assert.equal(await verifySection(note, target, '2026-01-02', async () => '## Stay\nGraça'), false);
  assert.equal(
    await verifySection(note, target, '2026-01-02', async (n) => {
      assert.equal(n, 1);
      return '## Stay\nAlfama\n## Other\nFood';
    }),
    true
  );
  assert.equal(citedSection('## Stay\nGraça', target), null);
});
