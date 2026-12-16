import assert from 'node:assert/strict';
import test from 'node:test';
import { DocumentDraft } from './draft';

/** A save function that records what it was given and answers with `versions` versions. */
function recorder(versions: number) {
  const calls: string[] = [];
  return { calls, save: async (markdown: string) => (calls.push(markdown), { versions: Array.from({ length: versions }) }) };
}

test('saving an edit makes one version with the draft', async () => {
  const draft = new DocumentDraft('Plan\n', 2);
  draft.loaded('Plan\n', true);
  draft.markdown = '## Plan\n\nThe **first** step.\n';
  const api = recorder(3);
  const result = await draft.save(api.save);
  assert.deepEqual(api.calls, ['## Plan\n\nThe **first** step.\n']);
  assert.deepEqual(result, { kind: 'saved', newer: false, versions: 3 });
});

test('nothing changed: no version, even when the editor would spell it differently', async () => {
  const draft = new DocumentDraft('* a\n* b\n', 1);
  draft.loaded('- a\n- b\n', true);
  const api = recorder(2);
  assert.deepEqual(await draft.save(api.save), { kind: 'unchanged' });
  // The editor sends its normalised text after a change undone: still nothing to save.
  draft.markdown = '- a\n- b\n';
  assert.deepEqual(await draft.save(api.save), { kind: 'unchanged' });
  assert.deepEqual(api.calls, []);
});

test('a version saved by the model during the edit is reported', async () => {
  const draft = new DocumentDraft('Plan\n', 2);
  draft.markdown = 'Plan, edited\n';
  // The model saved version 3 meanwhile; the person's save is version 4.
  const result = await draft.save(recorder(4).save);
  assert.deepEqual(result, { kind: 'saved', newer: true, versions: 4 });
});

test('a second save while one runs is ignored', async () => {
  const draft = new DocumentDraft('a\n', 1);
  draft.markdown = 'b\n';
  let release = () => {};
  const calls: string[] = [];
  const slow = (markdown: string) =>
    new Promise<{ versions: unknown[] }>((resolve) => {
      calls.push(markdown);
      release = () => resolve({ versions: [1, 2] });
    });
  const first = draft.save(slow);
  assert.equal(await draft.save(slow), null);
  release();
  assert.equal((await first)?.kind, 'saved');
  assert.equal(calls.length, 1);
});

test('only the first load sets what unchanged means', () => {
  const draft = new DocumentDraft('<b>x</b>\n', 1);
  draft.loaded('&lt;b&gt;x&lt;/b&gt;\n', false);
  draft.markdown = 'edited\n';
  // A reloaded frame reports on the draft; the version's report stands.
  draft.loaded('edited\n', true);
  assert.equal(draft.lossless, false);
  assert.ok(draft.changed);
});
