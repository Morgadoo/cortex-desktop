import assert from 'node:assert/strict';
import test from 'node:test';
import { modePillShown, THINKING, THINKING_ORDER } from './modes';
import { PROFILE_LABEL } from '../../core/profiles';
import { pillarOf } from '../../core/pillars';

test('the mode pill shows in Code only (R0.8)', () => {
  const chats = [
    { id: 'c', workdir: null },
    { id: 'k', workdir: '/home/ana/repo' },
    { id: 'p', workdir: null, projectId: 'p1' },
  ];
  assert.equal(modePillShown(pillarOf({ kind: 'home' }, chats)), false);
  assert.equal(modePillShown(pillarOf({ kind: 'chat', id: 'c' }, chats)), false);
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
