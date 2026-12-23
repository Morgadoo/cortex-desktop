import assert from 'node:assert/strict';
import test from 'node:test';
import { popOptimistic, Submissions } from './submissions';
import { draftAttachments, draftKey, recoverDraft } from './drafts';
import type { Attachment } from './composer/composer';

const image: Attachment = { name: 'image.png', text: '', image: { data: 'YQ==', mediaType: 'image/png' } };
const later: Attachment = { name: 'new.txt', text: 'later' };
const conversationId = 'c';
const failure = { type: 'error', conversationId, message: 'failure' } as const;

test('IPC rejection and failures after start but before storage both release the submission', async () => {
  const pending = new Submissions();
  const rejected = pending.begin(conversationId);
  pending.reject(conversationId);
  assert.equal(await rejected, false);
  const saving = pending.begin(conversationId);
  assert.equal(pending.receive(failure), false);
  pending.receive({ type: 'started', conversationId });
  assert.equal(pending.receive({ ...failure, conversationId: 'other' }), false);
  assert.equal(pending.receive(failure), true);
  assert.equal(await saving, false);
  assert.equal(pending.has(conversationId), false);
});

test('a saved message keeps the normal error and Continue path', async () => {
  const pending = new Submissions();
  const saving = pending.begin(conversationId);
  pending.receive({ type: 'started', conversationId });
  pending.receive({ type: 'submitted', conversationId, from: 1 });
  assert.equal(pending.receive(failure), false);
  assert.equal(await saving, true);
});

test('an image-only rejection leaves later typing and files intact', () => {
  const active = { draftKey: 'c', textarea: { value: 'later' }, attachments: [later] };
  recoverDraft('c', '', [image], active);
  assert.equal(active.textarea.value, 'later');
  assert.deepEqual(active.attachments, [image, later]);
});

test('a failed provisional chat returns attachments to the originating recipient only', () => {
  const key = draftKey(null, 'original');
  const active = { draftKey: draftKey(null, 'other'), textarea: { value: 'later' }, attachments: [later] };
  draftAttachments.set('provisional', [later]);
  recoverDraft(key, 'draft', [image], active, 'provisional');
  assert.deepEqual(draftAttachments.get(key), [image, later]);
  assert.equal(draftAttachments.has('provisional'), false);
  assert.equal(active.textarea.value, 'later');
  assert.deepEqual(active.attachments, [later]);
  assert.notEqual(draftKey(null, null, 'p'), draftKey(null, null, 'q'));
  draftAttachments.delete(key);
});

test('cancelling a queued turn before start releases its draft', async () => {
  const pending = new Submissions();
  const waiting = pending.begin(conversationId);
  assert.equal(pending.receive({ type: 'done', conversationId, cancelled: true }), true);
  assert.equal(await waiting, false);
});

test('returning to the original draft keeps edits from both visits', () => {
  const active = { draftKey: 'home', textarea: { value: 'later' }, attachments: [later] };
  draftAttachments.set('provisional', [image]);
  recoverDraft('home', 'earlier', [image], active, 'provisional');
  assert.equal(active.textarea.value, 'earlier\nlater');
  assert.deepEqual(active.attachments, [image, image, later]);
});

test('popOptimistic ignores missing and empty histories', () => {
  assert.equal(popOptimistic(undefined), false);
  assert.equal(popOptimistic([]), false);
});

test('popOptimistic preserves persisted turns and other roles without searching backwards', () => {
  const optimistic = { index: -1, role: 'user' };
  for (const last of [
    { index: 0, role: 'user' },
    { index: -1, role: 'assistant' },
  ]) {
    const turns = [optimistic, last];
    assert.equal(popOptimistic(turns), false);
    assert.deepEqual(turns, [optimistic, last]);
  }
});

test('popOptimistic rolls back a trailing optimistic user turn only once', () => {
  const saved = { index: 0, role: 'user' };
  const turns = [saved, { index: -1, role: 'user' }];
  assert.equal(popOptimistic(turns), true);
  assert.deepEqual(turns, [saved]);
  assert.equal(popOptimistic(turns), false);
  assert.deepEqual(turns, [saved]);
});
