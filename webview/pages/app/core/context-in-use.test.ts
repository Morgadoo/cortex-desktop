import assert from 'node:assert/strict';
import test from 'node:test';
import type { ContextInUse } from './api';
import { inUseItems, inUseText, leftOutNote } from './context-in-use';

const used = (over: Partial<ContextInUse> = {}): ContextInUse => ({
  instructions: true,
  decisions: 0,
  notebook: '2026-12-16T10:00:00Z',
  chats: [
    { id: 'a', title: 'Viagem' },
    { id: 'b', title: 'Voos' },
  ],
  chatsLeftOut: 0,
  sharing: 'cards',
  ...over,
});

test('the line says instructions, notebook and how many chats', () => {
  assert.equal(inUseText(used()), 'Using: Instructions + Notebook + 2 chats');
  assert.deepEqual(
    inUseItems(used()).map((i) => i.kind),
    ['instructions', 'notebook', 'chats']
  );
});

test('a chat with sharing off is not counted', () => {
  // The backend leaves it out of `chats`; the line counts what it is given.
  assert.equal(inUseText(used({ chats: [{ id: 'a', title: 'Viagem' }] })), 'Using: Instructions + Notebook + 1 chat');
});

test('only what is used is named, and nothing used shows no line', () => {
  assert.equal(inUseText(used({ instructions: false, notebook: null })), 'Using: 2 chats');
  assert.equal(inUseText(used({ chats: [], sharing: 'off' })), 'Using: Instructions + Notebook');
  assert.equal(inUseText(used({ instructions: false, notebook: null, chats: [] })), '');
  assert.deepEqual(inUseItems(null), []);
});

test('decisions in force are counted after the instructions', () => {
  assert.equal(inUseText(used({ decisions: 2 })), 'Using: Instructions + 2 decisions + Notebook + 2 chats');
  assert.equal(inUseText(used({ instructions: false, notebook: null, chats: [], decisions: 1 })), 'Using: 1 decision');
});

test('chats that did not fit are counted in the details', () => {
  assert.equal(leftOutNote(used()), null);
  assert.equal(leftOutNote(used({ chatsLeftOut: 3 })), '3 more chats did not fit in this chat’s context.');
});
