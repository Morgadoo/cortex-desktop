/** The classification of a memory: what counts, what the control says, and what it changes. */
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { byTag, installFakeDom } from '../../../testing/fake-dom';

installFakeDom();
const sent: unknown[] = [];
let marked: unknown;
const invoke = async (name: string, args: unknown) => {
  if (name !== 'chat_project_marks') return void sent.push([name, args]);
  if (marked instanceof Error) throw marked;
  return marked;
};
Object.assign(globalThis, { window: { __TAURI__: { core: { invoke } }, setTimeout, addEventListener: () => undefined } });
const { Marks, entryClassification, entryMenu, entryNow, pageAttachment } = await import('./classification');

test('a chat makes an entry confidential and never more open', () => {
  assert.equal(entryNow({ classification: null, byChat: false }), 'internal');
  assert.equal(entryNow({ classification: 'public', byChat: true }), 'confidential');
  assert.equal(entryNow({ classification: 'restricted', byChat: true }), 'restricted');
  assert.equal(entryNow({ classification: 'confidential', byChat: false }), 'confidential');
});

/** Chooses `level` in the menu of `entry`. */
async function choose(entry: { classification: 'internal' | 'confidential' | null; byChat: boolean }, level: string) {
  let changed = 0;
  let closed = 0;
  const menu = entryMenu(
    { id: 'one', ...entry },
    () => void closed++,
    () => void changed++
  );
  byTag(menu, 'button')
    .find((b) => b.textContent === level)!
    .fire('click');
  await new Promise((done) => setTimeout(done, 5));
  assert.equal(closed, 1);
  return { said: byTag(menu, 'p')[0]!.textContent, changed, sent: sent.splice(0) };
}

test('what is confidential is marked', () => {
  const shown = (classification: 'confidential' | null, byChat: boolean) => entryClassification({ id: 'one', classification, byChat }, () => undefined);
  assert.match(shown('confidential', false)!.textContent!, /Confidential/);
  assert.match(shown(null, true)!.textContent!, /Confidential/);
  assert.equal(shown(null, false), null);
});

test('the person changes a confidential entry, also one that a chat made so', async () => {
  const call = ['chat_classify_entry', { id: 'one', classification: 'internal' }];
  const own = await choose({ classification: 'confidential', byChat: false }, 'Internal');
  assert.deepEqual([own.changed, own.sent], [1, [call]]);
  assert.match(own.said, /only a model here/);
  // Its chat may be gone: "Internal" is a choice and not what it is already.
  const byChat = await choose({ classification: null, byChat: true }, 'Internal');
  assert.deepEqual([byChat.changed, byChat.sent], [1, [call]]);
  assert.match(byChat.said, /the chat it came from/);
});

test('a message gets no word of a confidential page', () => {
  const page = { id: '0123456789', title: 'Pay', body: 'The salary', classification: null };
  assert.match(JSON.stringify(pageAttachment({ ...page, byChat: false })), /Pay.*The salary/);
  const kept = pageAttachment({ ...page, byChat: true });
  assert.ok(!/Pay|salary/.test(JSON.stringify(kept)));
  assert.match(kept.text, /01234567 with knowledge_read/);
});

test("a project's view has the control, says what the mark does, and marks what its chat closes", async () => {
  let drawn = 0;
  for (const [kind, says] of [
    ['project-notebook', /connected folder stays there.*a Code task/],
    ['decision', /connected folder stays there.*a Code task/],
    ['task-list', /changes no more tasks/],
  ] as const) {
    const marks = new Marks('p', kind, () => void drawn++);
    assert.equal(marks.control(), null);
    // Before the first save there is nothing to classify.
    marked = { id: null, classification: 'confidential', byChat: [] };
    await marks.read();
    assert.equal(marks.control(), null);
    marked = { id: 'one', classification: 'confidential', byChat: ['Pay'] };
    await marks.read();
    assert.match(marks.control()!.textContent!, /Confidential/);
    assert.match(marks.badge('Pay')!.textContent!, /Confidential/);
    assert.equal(marks.badge('Garden'), null);
    const menu = marks.menu('one', 'confidential', () => undefined);
    const hints = byTag(menu, 'p').map((p) => p.textContent);
    assert.match(hints[0]!, /only a model here/);
    assert.match(hints[1]!, says);
    marked = { id: 'one', classification: 'public', byChat: [] };
    byTag(menu, 'button')
      .find((b) => b.textContent === 'Public')!
      .fire('click');
    await new Promise((done) => setTimeout(done, 5));
    assert.deepEqual(sent.splice(0), [['chat_set_artifact_classification', { id: 'one', classification: 'public' }]]);
    assert.equal(marks.badge('Pay'), null);
  }
  assert.equal(drawn, 3);
});

test('marks that cannot be read are said, and leave none of the earlier ones', async () => {
  const marks = new Marks('p', 'decision', () => undefined);
  assert.equal(marks.unread(), null);
  const good = { id: 'one', classification: 'confidential', byChat: ['Pay'] };
  for (const [now, badge] of [
    [good, true],
    [new Error('cannot be read'), false],
    [good, true],
  ] as const) {
    marked = now;
    await marks.read();
    assert.equal(!!marks.badge('Pay'), badge);
    assert.equal(!!marks.control(), badge);
    assert.equal(marks.byChat.length, badge ? 1 : 0);
    assert.equal(marks.unread()?.textContent ?? '', badge ? '' : 'Cortex could not check what is confidential here.');
  }
  for (const view of ['notebook', 'decisions', 'tasks']) {
    assert.match(readFileSync(`webview/pages/app/pages/project-${view}.ts`, 'utf8'), /marks\.unread\(\)/, view);
  }
});
