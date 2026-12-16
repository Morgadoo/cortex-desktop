import test from 'node:test';
import assert from 'node:assert/strict';
import type { Decision } from './api';
import { activeCount, byline, citedDecisions, firstSentence, groups, replacement } from './decision-log';

const d = (id: string, status: Decision['status'], at: string, extra: Partial<Decision> = {}): Decision => ({
  id,
  text: id,
  decidedAt: at,
  changedAt: at,
  source: null,
  by: { kind: 'person' },
  status,
  supersededBy: null,
  ...extra,
});

test('the tab groups proposals, decisions in force and earlier ones, and hides declined', () => {
  const log = [
    d('d0000001', 'active', '2026-12-10T10:00:00Z'),
    d('d0000002', 'active', '2026-12-12T10:00:00Z'),
    d('d0000003', 'proposed', '2026-12-11T10:00:00Z'),
    d('d0000004', 'superseded', '2026-12-09T10:00:00Z', { supersededBy: 'd0000002' }),
    d('d0000005', 'withdrawn', '2026-12-13T10:00:00Z'),
    d('d0000006', 'declined', '2026-12-13T10:00:00Z'),
  ];
  const g = groups(log);
  assert.deepEqual(
    g.active.map((x) => x.id),
    ['d0000002', 'd0000001']
  );
  assert.deepEqual(
    g.proposed.map((x) => x.id),
    ['d0000003']
  );
  assert.deepEqual(
    g.earlier.map((x) => x.id),
    ['d0000005', 'd0000004']
  );
  assert.equal(activeCount(log), 2);
  assert.equal(replacement(log[3]!, log)?.id, 'd0000002');
  assert.equal(replacement(log[0]!, log), undefined);
});

test('who decided', () => {
  assert.equal(byline(d('d1', 'active', '')), 'Decided by you');
  const cortex = { by: { kind: 'cortex' as const, model: null } };
  assert.equal(byline(d('d2', 'proposed', '', cortex)), 'Suggested by Cortex');
  assert.equal(byline(d('d3', 'active', '', cortex)), 'Suggested by Cortex, accepted by you');
});

test('an answer cites decisions by tag, with or without the space', () => {
  assert.deepEqual(citedDecisions('Alfama [decision: d1a2b3c4] and [decision:d1a2b3c4], [decision: d9f9f9f9]. Not [decision: x].'), ['d1a2b3c4', 'd9f9f9f9']);
});

test('marking an answer suggests its first sentence', () => {
  assert.equal(firstSentence('**Ficamos em Alfama.** Fica perto do rio [chat:1a2b3c4d#2].'), 'Ficamos em Alfama.');
  assert.equal(firstSentence('No stop here'), 'No stop here');
  assert.equal(firstSentence('x'.repeat(300), 20).length, 20);
});
