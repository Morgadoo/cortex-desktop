/** The visual states keep the vocabulary and tones used on the code board. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { statuses } from './status';
import { WORK_STATES } from '../core/work-state';
test('all work states have different icons and failures stand apart from approvals', () => {
  assert.equal(new Set(WORK_STATES.map((s) => statuses[s][0])).size, WORK_STATES.length);
  assert.equal(statuses.interrupted[1], 'failed');
  assert.equal(statuses.needsYou[1], 'needs');
  assert.equal(statuses.done[1], 'merged');
  assert.equal(statuses.archived[0], 'archive');
  assert.equal(statuses.scheduled[0], 'calendar');
});
