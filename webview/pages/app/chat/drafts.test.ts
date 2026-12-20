/** Agent drafts hold handles until Send and never match by display name. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { draftAttachments, draftKey, prepareFiles, stageFiles } from './drafts';
import type { Attachment } from './composer/composer';

test('a project choice and a drop stay with the selected agent, even when its composer is detached', async () => {
  const agents = [
    { id: 'a', name: 'Report' },
    { id: 'b', name: 'Reports' },
  ];
  const active = { draftKey: draftKey(null, agents[0]!.id), attachments: [] as Attachment[] };
  const pending = new File(['body'], 'notes.txt');
  stageFiles('a', [{ name: pending.name, text: '', pending }], active);
  const doc = { name: pending.name, text: '', document: { libraryId: 'lib', documentId: 'doc' } };
  stageFiles('b', [doc], active);
  assert.equal(active.attachments[0]?.pending, pending);
  assert.deepEqual(draftAttachments.get(draftKey(null, 'b')), [doc]);
  assert.equal(draftAttachments.has(draftKey(null)), false);
  assert.equal(draftKey('chat', 'a'), 'chat');
  active.attachments.splice(0, 1);
  assert.deepEqual(
    await prepareFiles(
      active.attachments,
      () => assert.fail('removed file read'),
      () => true
    ),
    []
  );
  draftAttachments.clear();
});

test('preparation stops on removal, failed read or recipient change', async () => {
  const pending = new File(['body'], 'notes.txt');
  const files = [{ name: pending.name, text: '', pending }];
  const read = async (file: File) => [{ name: file.name, text: await file.text() }];
  assert.deepEqual(await prepareFiles(files, read, () => true), [{ name: pending.name, text: 'body' }]);
  assert.equal(
    await prepareFiles(
      files,
      async () => [],
      () => true
    ),
    null
  );
  let recipient = 'a';
  const result = prepareFiles(files, read, () => recipient === 'a');
  recipient = 'b';
  assert.equal(await result, null);
  const removed = prepareFiles(files, read, () => true);
  files.pop();
  assert.equal(await removed, null);
});
