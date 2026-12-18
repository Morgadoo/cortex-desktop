/** Deleting an agent says how many routines go with it (R6.7). */
import assert from 'node:assert/strict';
import test from 'node:test';
import { agentTasksNote } from './agent-list';

test('the delete confirmation counts the routines that go with the agent', () => {
  assert.equal(agentTasksNote(1), 'It also deletes its routine.');
  assert.equal(agentTasksNote(3), 'It also deletes its 3 routines.');
});
