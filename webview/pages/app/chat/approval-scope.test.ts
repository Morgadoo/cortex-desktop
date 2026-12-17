/**
 * Approval cards stay in their own conversation: task A's request is not drawn in task B's view,
 * B is pointed to A instead, and requests of no conversation still show anywhere.
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import { approvalsFor, isWaiting, waitingElsewhere } from './approval-scope';

const req = (id: string, conversation: string | null) => ({ request_id: id, conversation_id: conversation });

test("task A's approval is not drawn in task B's chat", () => {
  const all = [req('approval-1', 'task-a')];
  assert.deepEqual(approvalsFor(all, 'task-b'), []);
  assert.deepEqual(
    approvalsFor(all, 'task-a').map((r) => r.request_id),
    ['approval-1']
  );
});

test("a view of no conversation draws none of a chat's requests", () => {
  assert.deepEqual(approvalsFor([req('approval-1', 'task-a')], null), []);
});

test('a request of no conversation shows in any view', () => {
  const all = [req('approval-1', null), req('approval-2', 'task-a')];
  assert.deepEqual(
    approvalsFor(all, 'task-b').map((r) => r.request_id),
    ['approval-1']
  );
  assert.deepEqual(
    approvalsFor(all, null).map((r) => r.request_id),
    ['approval-1']
  );
  assert.deepEqual(
    approvalsFor(all, 'task-a').map((r) => r.request_id),
    ['approval-1', 'approval-2']
  );
});

test('a view of several conversations draws unowned requests once, apart from its columns', () => {
  const all = [req('approval-1', null), req('approval-2', 'task-a')];
  assert.deepEqual(
    approvalsFor(all, 'task-a', false).map((r) => r.request_id),
    ['approval-2']
  );
  assert.deepEqual(approvalsFor(all, 'task-b', false), []);
});

test('the pointer names each other waiting conversation once, in the order they asked', () => {
  const all = [req('approval-1', 'task-a'), req('approval-2', 'task-c'), req('approval-3', 'task-a'), req('approval-4', 'task-b'), req('approval-5', null)];
  assert.deepEqual(waitingElsewhere(all, 'task-b'), ['task-a', 'task-c']);
  assert.deepEqual(waitingElsewhere(all, null), ['task-a', 'task-c', 'task-b']);
  assert.deepEqual(waitingElsewhere([req('approval-1', 'task-b')], 'task-b'), []);
});

test('the sidebar knows which chat waits', () => {
  const all = [req('approval-1', 'task-a'), req('approval-2', null)];
  assert.equal(isWaiting(all, 'task-a'), true);
  assert.equal(isWaiting(all, 'task-b'), false);
});

test("a mini app's requests are not pointed to from a chat (R6.10)", () => {
  const all = [req('approval-1', 'app:0190abcd'), req('approval-2', 'task-a')];
  assert.deepEqual(waitingElsewhere(all, 'task-b'), ['task-a']);
  assert.deepEqual(approvalsFor(all, 'task-b'), []);
  assert.deepEqual(approvalsFor(all, 'app:0190abcd', false), [all[0]]);
});
