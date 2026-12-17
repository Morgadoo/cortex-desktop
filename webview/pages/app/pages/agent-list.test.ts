/** Deleting an agent says how many scheduled tasks go with it (R6.7). */
import assert from 'node:assert/strict';
import test from 'node:test';
import { agentTasksNote } from './agent-list';

test('the delete confirmation counts the scheduled tasks that go with the agent', () => {
  assert.equal(agentTasksNote(1), 'It also deletes its scheduled task.');
  assert.equal(agentTasksNote(3), 'It also deletes its 3 scheduled tasks.');
});
