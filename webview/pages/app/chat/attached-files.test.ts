import test from 'node:test';
import assert from 'node:assert/strict';
import { byClass, byTag, installFakeDom } from '../../../testing/fake-dom';
import { attachedFiles } from './attached-files';

installFakeDom();

test('an attached document shows its name and opens in place, without a count of lines', () => {
  const { rest, files } = attachedFiles('Sum this up.\n\n<attachment name="Report.docx">\nFirst line\nSecond line\n</attachment>');
  assert.equal(rest, 'Sum this up.');
  assert.equal(files.length, 1);
  assert.equal(byTag(files[0], 'summary')[0]!.textContent, 'Report.docx');
  assert.equal(byTag(files[0], 'pre')[0]!.textContent, 'First line\nSecond line');
});

test("a file kept to be searched is translated around its name, which stays the person's", () => {
  const { rest, files } = attachedFiles('Compare.\n\n(Attached and kept in the "Uploads" library: "Big report.pdf". Search it with search_library for what the request needs, or read a file whole with read_document.)');
  assert.equal(rest, 'Compare.');
  assert.ok(files[0]!.classList.contains('app-text'));
  assert.equal(byClass(files[0], 'no-translate')[0]!.textContent, 'Big report.pdf');
  assert.equal(byTag(files[0], 'small')[0]!.textContent, 'Kept in Uploads');
  assert.ok(byTag(files[0], 'small')[0]!.classList.contains('app-text'));
});

test('files kept with an id show their names only, also a name with a bracket', () => {
  const id = '3f2b8c1e-0000-4000-8000-1234567890ab';
  const { rest, files } = attachedFiles(`Add up.\n\n(Attached and kept in the "Uploads" library: "data (1).csv" [${id}], "b.txt" [${id}]. Search it with search_library for what the request needs, or read a file whole with read_document.)`);
  assert.equal(rest, 'Add up.');
  assert.deepEqual(
    files.map((f) => byClass(f, 'no-translate')[0]!.textContent),
    ['data (1).csv', 'b.txt']
  );
});

test('a chat mentioned by reference is a chip with its title, or with none a word for it', () => {
  const { rest, files } = attachedFiles('And this one?\n\n<chat id="c1" title="Garden"/>\n\n<artifact id="a1"/>');
  assert.equal(rest, 'And this one?');
  assert.deepEqual(
    files.map((f) => f.textContent),
    ['Garden', 'Untitled']
  );
});

test('a library document sent by reference is a chip with its name, not its markup', () => {
  const { rest, files } = attachedFiles('Sum it up.\n\n<document library="l1" id="d1" title="pay.txt"/>');
  assert.equal(rest, 'Sum it up.');
  assert.deepEqual(
    files.map((f) => f.textContent),
    ['pay.txt']
  );
});
