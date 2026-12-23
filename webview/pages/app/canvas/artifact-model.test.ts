import assert from 'node:assert/strict';
import test from 'node:test';
import { type Artifact, addExport, changeSummary, exportsFor, foldLabel, headerModel, kindOf, reviewActions, reviewOf, reviewOpensOnChanges } from './artifact-model';

const artifact = (kind: string, contents: string[]): Artifact => ({
  id: 'a1',
  conversationId: 'c1',
  title: 'Plan',
  kind,
  versions: contents.map((content, i) => ({ content, author: i % 2 ? 'assistant' : 'user', at: '2026-12-16T10:00:00Z' })),
});

test('every type gets the same header, with its label, version, views and exports', () => {
  const expected: [string, string, string[], string[]][] = [
    ['document', 'Document', ['view', 'source'], ['markdown', 'copy']],
    ['slides', 'Presentation', ['view', 'source'], []],
    ['sheet', 'Sheet', ['view', 'source'], ['workbook', 'copy']],
    ['app', 'App', ['view', 'source'], ['page', 'copy']],
    ['diagram', 'Diagram', ['view', 'source'], ['svg', 'png', 'mermaid']],
    ['code', 'Code', ['view'], ['file', 'copy']],
    ['image', 'Image', ['view'], ['file']],
  ];
  for (const [kind, label, views, exports] of expected) {
    const model = headerModel(artifact(kind, ['a', 'b', 'c']));
    assert.equal(model.title, 'Plan');
    assert.equal(model.kind, kind);
    assert.equal(model.typeLabel, label, kind);
    assert.deepEqual(model.version, { number: 3, count: 3 });
    assert.deepEqual(model.views, views, kind);
    assert.deepEqual(
      model.exports.map((e) => e.id),
      exports,
      kind
    );
  }
});

test('the header names the version on screen, and an unknown kind reads as a document', () => {
  assert.deepEqual(headerModel(artifact('document', ['a', 'b', 'c']), 0).version, { number: 1, count: 3 });
  assert.equal(headerModel(artifact('whiteboard', ['a'])).typeLabel, 'Document');
});

test('an added export comes after the existing ones, for its type only', () => {
  addExport('document', { id: 'docx', label: 'Word (.docx)', run: () => undefined });
  assert.deepEqual(
    exportsFor('document').map((e) => e.id),
    ['markdown', 'copy', 'docx']
  );
  assert.ok(!exportsFor('sheet').some((e) => e.id === 'docx'));
  // The same id replaces the entry instead of adding a second one.
  addExport('document', { id: 'docx', label: 'Word', run: () => undefined });
  assert.equal(exportsFor('document').filter((e) => e.id === 'docx').length, 1);
});

test('a review compares the version before the change with the one it saved', () => {
  const a = artifact('document', ['one', 'two', 'three']);
  const review = reviewOf(a, 2)!;
  assert.equal(review.before.content, 'one');
  assert.equal(review.after.content, 'two');
  assert.equal(review.undoTo, 1);
  assert.equal(reviewOf(a, 1), null);
  assert.equal(reviewOf(a, 9), null);
});

test('a review opens on the lines of a text and on the result of everything else', () => {
  const opens = ['document', 'code', 'app', 'slides', 'sheet', 'diagram', 'image'].map((kind) => [kind, reviewOpensOnChanges(kindOf(kind))]);
  assert.deepEqual(Object.fromEntries(opens), { document: true, code: true, app: false, slides: false, sheet: false, diagram: false, image: false });
});

test('undo restores the previous version as a new one; accept saves nothing', async () => {
  const a = artifact('document', ['mine', 'the model’s']);
  const calls: [string, number][] = [];
  const api = {
    restore: async (id: string, version: number): Promise<Artifact> => {
      calls.push([id, version]);
      const restored = a.versions[version - 1]!;
      return { ...a, versions: [...a.versions, { ...restored, author: 'user' }] };
    },
  };
  const accepted = reviewActions(api, a, 2).accept();
  assert.equal(calls.length, 0);
  assert.equal(accepted.versions.length, 2);
  assert.equal(accepted.versions[1]!.content, 'the model’s');
  const undone = await reviewActions(api, a, 2).undo();
  assert.deepEqual(calls, [['a1', 1]]);
  assert.equal(undone.versions.length, 3);
  assert.equal(undone.versions[2]!.content, 'mine');
  // History keeps the model's version.
  assert.equal(undone.versions[1]!.content, 'the model’s');
});

test('the change summary is one whole sentence with the right forms', () => {
  assert.equal(changeSummary(1, 1), '1 line added, 1 line removed');
  assert.equal(changeSummary(1, 3), '1 line added, 3 lines removed');
  assert.equal(changeSummary(2, 1), '2 lines added, 1 line removed');
  assert.equal(changeSummary(4, 0), '4 lines added, 0 lines removed');
  assert.equal(changeSummary(0, 0), 'No lines changed.');
  assert.equal(foldLabel(1), '… 1 unchanged line');
  assert.equal(foldLabel(7), '… 7 unchanged lines');
});
