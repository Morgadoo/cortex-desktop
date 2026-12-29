import assert from 'node:assert/strict';
import test from 'node:test';
import type { Part } from '../core/api';
import { ANSWER_MENU, collapseActivity, conversationGroups, hidesStep, lastShown, leavesOut, moreOf, newestWork, visible } from './simple-mode';
import type { Segment } from './transcript';

test('the + menu shows four entries and More… in simple mode, all fifteen in advanced', () => {
  assert.deepEqual(visible('plus', false), ['upload', 'folders', 'projects', 'web-search', 'more']);
  assert.deepEqual(visible('plus', true), ['upload', 'recent', 'improve', 'folders', 'skills', 'knowledge', 'connectors', 'projects', 'libraries', 'workflows', 'chats', 'canvas', 'image', 'tools', 'reset']);
  assert.ok(!visible('plus', true).includes('more'));
});

test('a thought alone is no answer, and a thought after a step does not hide that the reply stopped there', () => {
  const thought: Part = { kind: 'reasoning', text: 'First compare the dates.' };
  const said: Part = { kind: 'text', text: 'The second week.' };
  const step = { kind: 'tool', callId: 'a', name: 'web_search', arguments: {}, output: '{}', isError: false } as Part;
  assert.equal(newestWork([thought]), undefined);
  assert.equal(newestWork([]), undefined);
  assert.equal(newestWork([thought, step, thought]), step);
  assert.equal(newestWork([step, thought, said]), said);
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

test('⋯ under an answer holds every action the row has no icon for, in every mode', () => {
  assert.deepEqual([...ANSWER_MENU], ['fold', 'bookmark', 'decision', 'edit', 'branch', 'translate', 'actions', 'read-aloud', 'vault']);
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

const step = (name: string) => ({ kind: 'tool', callId: name, name, arguments: {}, output: 'ok', isError: false }) as unknown as Part;

test('Cortex’s own preparation is no step of a reply without advanced options', () => {
  const words = { kind: 'text', text: 'Let me look.' } as Part;
  const parts = [step('find_tools'), step('web_search'), step('read_tool_output'), words, step('fold_context')];
  assert.deepEqual(
    parts.map((p) => leavesOut(p, false)),
    [true, false, true, false, true]
  );
  assert.ok(!parts.some((p) => leavesOut(p, true)));
  // What the live line follows is the newest part that shows.
  assert.equal(lastShown(parts, false), 3);
  assert.equal(lastShown(parts, true), 4);
  assert.equal(lastShown([step('find_tools')], false), -1);
  assert.equal(lastShown([], false), -1);
});

test('nothing done for the person is left out', () => {
  for (const name of ['web_search', 'browser__fetch', 'bash__run', 'filesystem__fs_read', 'canvas', 'delegate', 'use_skill', 'mcp-notion__search_pages']) assert.ok(!hidesStep(name, false), name);
});

test('a command that ran by itself with nothing to say leaves no line, and one with a reason does', () => {
  const said = (text: string): Part => ({ kind: 'notice', text });
  for (const advanced of [false, true]) {
    assert.ok(leavesOut(said('Allowed automatically: No explicit risk detected'), advanced));
    assert.ok(!leavesOut(said('Allowed automatically: this goes beyond what you asked'), advanced));
    assert.ok(!leavesOut(said('Blocked automatically: it sends your data elsewhere'), advanced));
  }
});
