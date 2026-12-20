/** Project and group scope precede every status count and the sidebar split. */
import test from 'node:test';
import assert from 'node:assert/strict';
import type { ConversationSummary } from './generated/ipc';
import { navigate, back, state } from './state';
import { matches, inStatus, sidebarChat, chatHistory, groupDrop, neighbour, chatDays, chatIcon, newProjectName } from './chat-organisation';
test('only assignment offers a first or distinct project, including a partial match', () => {
  const projects = [{ name: 'Garden' }];
  assert.equal(newProjectName(' Garden ', [], false), 'Garden');
  assert.equal(newProjectName('garden', projects, false), '');
  assert.equal(newProjectName('  ', projects, false), '');
  assert.equal(newProjectName('Gard', projects, false), 'Gard');
  assert.equal(newProjectName('Gard', projects, true), '');
});
const chat = { id: 'a', title: 'Garden', tags: ['Spring'], projectId: 'p', unread: true, pinned: true, archived: false } as ConversationSummary;
test('overview separates local midnight and marks code chats without a directory label', () => {
  const at = (hour: number) => ({ ...chat, updatedAt: new Date(2026, 11, 20, hour).toISOString() });
  const code = { ...at(1), workdir: 'internal-branch' };
  const days = chatDays([at(-1), at(0), code]);
  assert.deepEqual([...days.keys()], ['2026-12-20', '2026-12-19']);
  assert.deepEqual(days.get('2026-12-20'), [code, at(0)]);
  assert.equal(chatIcon(code), 'code');
});
test('pinned project chats stay in Chat, excluding agent, Code and archive', () => {
  assert.ok(sidebarChat(chat, undefined));
  assert.ok(sidebarChat(chat, 'p'));
  assert.ok(!sidebarChat(chat, null));
  for (const extra of [{ agentId: 'a' }, { workdir: 'code' }, { archived: true }]) assert.ok(!sidebarChat({ ...chat, ...extra }, 'p'));
});
test('title, tag, project and group intersect before counts', () => {
  const rows = [chat, { ...chat, archived: true }, { ...chat, projectId: null }, { ...chat, id: 'b' }].filter((c) => matches(c, 'p', 'spring', 'g', { a: 'g' }));
  assert.equal(rows.length, 2);
  for (const status of ['all', 'archived', 'pinned', 'unread'] as const) assert.equal(rows.filter((c) => inStatus(c, status)).length, 1);
  assert.ok(matches(chat, undefined, 'gard', null, {}));
  assert.ok(!matches(chat, undefined, 'missing', null, {}));
});

test('Back restores the filtered result and a new visit starts fresh', () => {
  globalThis.requestAnimationFrame ??= () => 0;
  navigate({ kind: 'page', page: 'chats' });
  const saved = { project: 'p', query: 'Spring', layout: 'cards', status: 'pinned', scroll: 90, id: 'a' } as const;
  chatHistory.set(state.view, saved);
  navigate({ kind: 'chat', id: 'a' });
  back();
  assert.deepEqual(chatHistory.get(state.view), saved);
  navigate({ kind: 'page', page: 'chats' });
  assert.equal(chatHistory.get(state.view), undefined);
});
test('same, missing and stale targets do nothing; a move has one destination and predictable focus', () => {
  const data = { groups: [{ id: 'g', name: 'Read', colour: 'blue' as const }], membership: { a: 'g' } };
  assert.equal(groupDrop('a', 'g', 'g', data), null);
  assert.equal(groupDrop('a', null, 'g', data), null);
  assert.equal(groupDrop('a', 'g', 'deleted', data), null);
  assert.deepEqual(groupDrop('a', 'g', null, data), { kind: 'move', chat: 'a', from: 'g', to: null });
  assert.equal(neighbour(['a', 'b'], ['b'], 'a'), 'b');
  assert.equal(neighbour(['a'], [], 'a'), '');
});
