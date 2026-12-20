/** The project picker stores one ID and opens only a listed board. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { byTag, installFakeDom } from '../../../testing/fake-dom';
import { state } from '../core/state';
import { projectRepository } from './project-repository';

installFakeDom();
test('None offers inline setup without opening a board or leaving the project', () => {
  state.view = { kind: 'project', id: 'one' };
  let picked = false;
  const root = projectRepository(
    null,
    [],
    async () => {},
    () => {
      picked = true;
    }
  );
  const add = byTag(root, 'button')[0]!;
  assert.ok(add.textContent.includes('Add repository'));
  add.fire('click');
  assert.ok(picked);
  assert.deepEqual(state.view, { kind: 'project', id: 'one' });
});
const repos = [
  { id: 'a', name: 'First' },
  { id: 'b', name: 'Second' },
];

test('choose a repository, reopen its board and clear the choice', async () => {
  globalThis.requestAnimationFrame ??= () => 0;
  const saved: (string | null)[] = [];
  const render = () =>
    projectRepository(saved[saved.length - 1] ?? null, repos, async (id) => {
      saved.push(id);
    });
  const initial = render();
  assert.deepEqual(
    byTag(initial, 'option').map((o) => o.textContent),
    ['None', 'First', 'Second']
  );
  assert.equal(byTag(initial, 'button').length, 0);
  const choose = (root: HTMLElement, value: string) => Object.assign(byTag(root, 'select')[0]!, { value }).fire('change');
  choose(initial, 'b');
  await Promise.resolve();
  const linked = render();
  assert.ok(byTag(linked, 'option')[2]!.attributes.has('selected'));
  byTag(linked, 'button')[0]!.fire('click');
  assert.deepEqual(state.view, { kind: 'board', repoId: 'b' });
  assert.equal(state.pillar, 'code');
  choose(linked, '');
  assert.deepEqual(saved, ['b', null]);
  assert.equal(byTag(render(), 'button').length, 0);
});

test('a removed repository has no board action and a failed change restores the selection', async () => {
  const root = projectRepository('gone', repos, async () => {
    throw new Error('save failed');
  });
  assert.equal(byTag(root, 'button').length, 0);
  assert.ok(byTag(root, 'option')[1]!.attributes.has('disabled'));
  const select = Object.assign(byTag(root, 'select')[0]!, { value: 'a' });
  select.fire('change');
  await Promise.resolve();
  assert.equal(select.value, 'gone');
});
