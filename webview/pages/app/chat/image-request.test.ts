import test from 'node:test';
import assert from 'node:assert/strict';
import { byTag, installFakeDom } from '../../../testing/fake-dom';
import { ImageCheck, imageFailureNotice, imageResult } from './image-request';

test('image mode preserves text and attachments when setup is missing or cannot be read', async () => {
  const check = new ImageCheck();
  const draft = { text: 'a tree', attachments: ['photo.png'] };
  let sends = 0;
  let setups = 0;
  for (const read of [async () => ({ imageModel: null }), async () => Promise.reject(new Error('offline'))]) {
    if (
      await check.allow(
        true,
        read,
        () => true,
        () => setups++
      )
    ) {
      sends++;
      draft.text = '';
      draft.attachments = [];
    }
  }
  assert.equal(sends, 0);
  assert.equal(setups, 2);
  assert.deepEqual(draft, { text: 'a tree', attachments: ['photo.png'] });
});

test('one image check per visit ignores double Enter and stale success or failure', async () => {
  const check = new ImageCheck();
  let reads = 0;
  let current = true;
  const ask = (model: string | null) =>
    check.allow(
      true,
      async () => {
        reads++;
        return { imageModel: model };
      },
      () => current,
      () => assert.fail('stale setup')
    );
  const first = ask('openai/alias');
  const second = ask('openai/alias');
  assert.deepEqual(await Promise.all([first, second]), [true, false]);
  assert.equal(reads, 1);
  const old = ask('openai/alias');
  current = false;
  assert.equal(await old, false);
  assert.equal(await ask(null), false);
  assert.equal(
    await check.allow(
      false,
      () => assert.fail(),
      () => true,
      () => assert.fail()
    ),
    true
  );
});

test('image cards only preview workspace receipts and never render provider output', () => {
  for (const raw of [null, '{}', 'unexpected response', '{"files":"invalid"}', '{"file":"images/../file.png"}']) {
    assert.deepEqual(imageResult(raw, false), { files: [], artifacts: [], problem: 'failed' });
  }
  assert.equal(imageResult('File Not Found', true).problem, 'unavailable');
  assert.equal(imageResult('There is no image at images/missing.png.', true).problem, 'reference');
  assert.equal(imageResult('No image was attached in this conversation.', true).problem, 'reference');
  assert.equal(imageResult('[privado-blocked:media] Blocked by Privado', true).problem, 'private');
  const file = 'images/one.png';
  assert.deepEqual(imageResult(JSON.stringify({ file }), false), { files: [file], artifacts: [], problem: null });
  assert.deepEqual(imageResult(JSON.stringify({ files: [file], artifacts: ['id'], failed: ['IMAGE_SERVICE_UNAVAILABLE'] }), false), { files: [file], artifacts: ['id'], problem: 'unavailable' });
});

test('the media egress refusal hides the model action, including in partial batches', () => {
  installFakeDom();
  const raw = '[privado-blocked:media] Blocked by Privado: media. Nothing was sent.';
  const refusal = '[privado-blocked:media] Blocked by Privado: the image or video would be made by a service outside this computer. Nothing was sent.';
  for (const result of [imageResult(raw, true), imageResult(refusal, true), imageResult(JSON.stringify({ file: 'images/one.png', failed: [refusal] }), false)]) {
    assert.equal(result.problem, 'private');
    const notice = imageFailureNotice(result.problem!, () => assert.fail());
    assert.equal(byTag(notice, 'button').length, 0);
    assert.equal(notice[0]?.textContent, 'Private keeps it on this computer');
  }
  let opened = false;
  const notice = imageFailureNotice('unavailable', () => {
    opened = true;
  });
  const actions = byTag(notice, 'button');
  assert.equal(actions.length, 1);
  actions[0]!.fire('click');
  assert.equal(opened, true);
});
