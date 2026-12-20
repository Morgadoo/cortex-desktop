/** Projects have the same ordering and counts at either density. */
import assert from 'node:assert/strict';
import test from 'node:test';
import type { Project, ConversationSummary } from '../core/generated/ipc';
import { projectRows, age } from './project-browser';
test('activity, unique agents, sorting and description search', () => {
  const projects = ['A', 'Z'].map((name) => ({ name, id: name, instructions: name === 'Z' ? 'Garden\nprivate' : ' ' }) as Project);
  const chats = [false, false, true].map((archived) => ({ projectId: 'Z', archived, agentId: 'a', updatedAt: '2026-01-01' }) as ConversationSummary);
  const rows = (q = '', alpha = false) => projectRows(projects, chats, [], null, q, alpha, 'en');
  assert.equal(rows()[0]!.project.name, 'Z');
  assert.equal(rows('', true)[0]!.project.name, 'A');
  assert.equal(rows('GARDEN').length, 1);
  assert.equal(rows()[0]!.agents, 1);
  assert.equal(rows()[0]!.chats, 2);
  assert.equal(rows('private').length, 0);
  assert.match(age(1, 'pt-PT', 7200001), /2/);
});
