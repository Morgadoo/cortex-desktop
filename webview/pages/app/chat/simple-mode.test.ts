import assert from 'node:assert/strict';
import test from 'node:test';
import { collapseActivity, conversationGroups, moreOf, visible } from './simple-mode';
import type { Segment } from './transcript';

test('the + menu shows four entries and More… in simple mode, all fifteen in advanced', () => {
  assert.deepEqual(visible('plus', false), ['upload', 'folders', 'projects', 'web-search', 'more']);
  assert.deepEqual(visible('plus', true), ['upload', 'recent', 'improve', 'folders', 'skills', 'knowledge', 'connectors', 'projects', 'libraries', 'workflows', 'chats', 'canvas', 'image', 'tools', 'reset']);
  assert.ok(!visible('plus', true).includes('more'));
});

test('More… adds exactly the advanced entries simple mode does not show, in advanced order', () => {
  assert.deepEqual(moreOf('plus'), ['recent', 'improve', 'skills', 'knowledge', 'connectors', 'libraries', 'workflows', 'chats', 'canvas', 'image', 'tools', 'reset']);
  const together = new Set([...visible('plus', false), ...moreOf('plus')]);
  for (const id of visible('plus', true)) assert.ok(together.has(id), id);
});

test('the header keeps the title, a Code session’s tools and Share in simple mode', () => {
  assert.deepEqual(visible('header', false), ['title', 'code', 'share']);
  assert.deepEqual(visible('header', true), ['title', 'code', 'debug', 'usage', 'outline', 'bookmarks', 'outputs', 'pin', 'share']);
});

test('an answer shows copy, regenerate, good, bad and ⋯ in simple mode; ⋯ holds the rest', () => {
  assert.deepEqual(visible('turn', false), ['copy', 'regenerate', 'good', 'bad', 'more']);
  assert.deepEqual(visible('turn', true), ['good', 'bad', 'regenerate', 'copy', 'fold', 'bookmark', 'decision', 'edit', 'branch', 'translate', 'actions', 'read-aloud']);
  assert.deepEqual(moreOf('turn'), ['fold', 'bookmark', 'decision', 'edit', 'branch', 'translate', 'actions', 'read-aloud']);
});

test('the conversation menu keeps all eighteen actions across two submenus', () => {
  const { exports, secondary } = conversationGroups();
  assert.deepEqual(exports, ['markdown', 'pdf', 'image', 'json', 'link']);
  assert.deepEqual(new Set([...exports, ...secondary]), new Set(moreOf('conversation')));
  assert.deepEqual(visible('conversation', false), ['rename', 'pin', 'move', 'share-export', 'archive', 'delete']);
  assert.equal(visible('conversation', true).length, 18);
  for (const id of ['rename', 'pin', 'move', 'archive', 'delete'] as const) assert.ok(visible('conversation', true).includes(id), id);
});

test('a finished answer’s activity becomes one line where the first was, text order kept', () => {
  // search, text, search, page read, text
  const segments: Segment[] = [
    { kind: 'group', indices: [0] },
    { kind: 'part', index: 1 },
    { kind: 'group', indices: [2, 3] },
    { kind: 'part', index: 4 },
  ];
  assert.deepEqual(collapseActivity(segments), [
    { kind: 'group', indices: [0, 2, 3] },
    { kind: 'part', index: 1 },
    { kind: 'part', index: 4 },
  ]);
});

test('text first, then tools: the line stands where the tools began', () => {
  const segments: Segment[] = [
    { kind: 'part', index: 0 },
    { kind: 'group', indices: [1, 2] },
    { kind: 'part', index: 3 },
    { kind: 'group', indices: [4] },
  ];
  assert.deepEqual(collapseActivity(segments), [
    { kind: 'part', index: 0 },
    { kind: 'group', indices: [1, 2, 4] },
    { kind: 'part', index: 3 },
  ]);
});

test('an answer without tools is left as it is', () => {
  const segments: Segment[] = [
    { kind: 'part', index: 0 },
    { kind: 'part', index: 1 },
  ];
  assert.deepEqual(collapseActivity(segments), segments);
  assert.deepEqual(collapseActivity([]), []);
});
