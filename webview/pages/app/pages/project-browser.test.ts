/** Projects have the same ordering and counts at either density. */
import assert from 'node:assert/strict';
import test from 'node:test';
import type { CodeTask, Project, ConversationSummary } from '../core/generated/ipc';
import { projectRows, age } from './project-browser';
test('activity, unique agents, sorting and description search', () => {
  const projects = ['A', 'Z'].map((name): Project => ({ name, id: name, repoIds: [], agentIds: ['a'], instructions: name === 'Z' ? 'Garden\nprivate' : ' ', tone: '', icon: '', libraryId: null, shareMode: 'cards', sources: [] }));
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
test('assigned agents count before their first chat and only project work affects recency', () => {
  const project = { id: 'p', name: 'Project', instructions: '', repoIds: ['one', 'two'], agentIds: ['a'] } as Project;
  const code = [{ id: 'task', repoId: 'two', updatedAt: '2026-01-01' }] as CodeTask[];
  const row = (chats: ConversationSummary[]) => projectRows([project], chats, code, null, '', false, 'en')[0]!;
  assert.equal(row([]).agents, 1);
  assert.equal(row([]).at, Date.parse('2026-01-01'));
  assert.equal(row([{ codeTaskId: 'task', runStart: { attribution: { projectId: 'other' } } } as ConversationSummary]).at, 0);
  const attributed = (projectId: string) => ({ archived: true, projectId, codeTaskId: 'task', runStart: { attribution: { projectId } } }) as ConversationSummary;
  const mine = attributed('p');
  const other = attributed('other');
  assert.equal(row([mine, mine]).at, Date.parse('2026-01-01'));
  assert.equal(row([mine]).chats, 0);
  assert.equal(row([mine, other, mine]).at, 0);
  assert.equal(row([other, mine]).at, 0);
  const claims = ['p', 'other'].map((projectId) => ({ archived: true, codeTaskId: 'task', runStart: { attribution: { projectId } } }) as ConversationSummary);
  assert.equal(row(claims).at, 0);
  assert.equal(row(claims.reverse()).at, 0);
  assert.equal(row(claims.slice(1)).at, Date.parse('2026-01-01'));
});
