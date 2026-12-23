import assert from 'node:assert/strict';
import test from 'node:test';
import { cyclesMode, modePillShown, THINKING, THINKING_ORDER } from './modes';
import { PROFILE_LABEL } from '../../core/profiles';
import { pillarOf } from '../../core/pillars';

test('the mode pill shows in Chat and Code', () => {
  const chats = [
    { id: 'c', workdir: null },
    { id: 'k', workdir: '/home/ana/repo' },
    { id: 'p', workdir: null, projectId: 'p1' },
  ];
  assert.equal(modePillShown(pillarOf({ kind: 'home' }, chats)), true);
  assert.equal(modePillShown(pillarOf({ kind: 'chat', id: 'c' }, chats)), true);
  assert.equal(modePillShown(pillarOf({ kind: 'chat', id: 'p' }, chats)), false);
  assert.equal(modePillShown(pillarOf({ kind: 'home', projectId: 'p1' }, chats)), false);
  assert.equal(modePillShown(pillarOf({ kind: 'chat', id: 'k' }, chats)), true);
  assert.equal(modePillShown(pillarOf({ kind: 'home', code: true }, chats)), true);
});

test('no thinking level is named after a model profile', () => {
  const profiles = new Set(Object.values(PROFILE_LABEL));
  assert.deepEqual(THINKING_ORDER, ['fast', 'low', 'think', 'deep']);
  for (const level of THINKING_ORDER) assert.ok(!profiles.has(THINKING[level].label), THINKING[level].label);
});

test('Shift+Tab from an empty box goes back in a chat and cycles the mode in Code', () => {
  const back = { key: 'Tab', code: 'Tab', shiftKey: true, ctrlKey: false, altKey: false, metaKey: false };
  assert.equal(cyclesMode(back, '', false), false);
  assert.equal(cyclesMode({ ...back, key: 'ISO_Left_Tab' }, '', false), false);
  assert.equal(cyclesMode(back, 'Olá', false), true);
  assert.equal(cyclesMode(back, '', true), true);
  // Rebound to another key, the mode shortcut works as before.
  assert.equal(cyclesMode({ ...back, key: 'm', code: 'KeyM', shiftKey: false, ctrlKey: true }, '', false), true);
});
