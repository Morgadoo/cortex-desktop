import assert from 'node:assert/strict';
import test from 'node:test';
import { needsFolder, repositoryOf } from './workdir';

test('a .git folder, or a folder inside it, means its repository', () => {
  assert.equal(repositoryOf('/home/ana/demo-repo/.git'), '/home/ana/demo-repo');
  assert.equal(repositoryOf('/home/ana/demo-repo/.git/'), '/home/ana/demo-repo');
  assert.equal(repositoryOf('/home/ana/demo-repo/.git/hooks'), '/home/ana/demo-repo');
  assert.equal(repositoryOf('C:\\work\\demo-repo\\.git'), 'C:\\work\\demo-repo');
  assert.equal(repositoryOf('/.git'), '/');
});

test('other folders are left as they are', () => {
  assert.equal(repositoryOf('/home/ana/demo-repo'), null);
  assert.equal(repositoryOf('/home/ana/.github'), null);
  assert.equal(repositoryOf('/home/ana/my.git'), null);
  assert.equal(repositoryOf('/home/ana/Pasta Preços'), null);
  assert.equal(repositoryOf('.git'), null);
});

test('only a new Code send without a folder asks for one', () => {
  assert.equal(needsFolder(null, true, null), true);
  assert.equal(needsFolder(null, true, 'work'), false);
  assert.equal(needsFolder(null, false, null), false);
  assert.equal(needsFolder('id', true, null), false);
});
