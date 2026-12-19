/** Project and group scope precede every status count and the sidebar split. */
import test from 'node:test';
import assert from 'node:assert/strict';
import type { ConversationSummary } from './generated/ipc';
import { matches, inStatus, sidebarChat } from './chat-organisation';
const chat = { id: 'a', title: 'Garden', tags: ['Spring'], projectId: 'p', unread: true, pinned: true, archived: false } as ConversationSummary;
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
