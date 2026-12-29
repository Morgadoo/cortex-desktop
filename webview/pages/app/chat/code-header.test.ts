/**
 * A Code chat's header: only the folder, the title, Changes and Terminal in the bar, everything
 * else in ⋯; long titles and folders keep their whole text in tooltips; and the modes' labels.
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import { codeHeader, crumbLabels, folderName } from './code-header';
import { MODE_ORDER, MODES, modeOrder } from './composer/modes';

test('the bar holds only Changes, Terminal and ⋯, in both modes', () => {
  for (const advanced of [false, true]) assert.deepEqual(codeHeader(advanced, true).bar, ['changes', 'terminal', 'more']);
});

test('without git the bar holds only ⋯, and Files stays in it', () => {
  const { bar, menu } = codeHeader(false, false);
  assert.deepEqual(bar, ['more']);
  assert.equal(menu[0], 'files');
});

test('simple mode: ⋯ holds Files, Restore points, the run group and Share', () => {
  assert.deepEqual(codeHeader(false, true).menu, ['files', 'points', 'run', 'share']);
});

test('advanced mode: ⋯ holds every other header control', () => {
  assert.deepEqual(codeHeader(true, true).menu, ['files', 'points', 'run', 'debug', 'usage', 'outline', 'bookmarks', 'outputs', 'pin', 'share']);
});

test('nothing in the bar is also in the menu', () => {
  for (const advanced of [false, true]) {
    const { bar, menu } = codeHeader(advanced, true);
    assert.deepEqual(
      bar.filter((id) => (menu as string[]).includes(id)),
      []
    );
  }
});

test('a long title and folder keep their whole text in the tooltips', () => {
  const title = 'Corrigir o cálculo da média quando a lista vem vazia e acrescentar testes para os casos limite';
  const workdir = '/home/ana/projetos/um-repositorio-com-um-nome-mesmo-muito-comprido-para-caber';
  const labels = crumbLabels(title, workdir);
  assert.equal(labels.title, title);
  assert.equal(labels.titleTip, title);
  assert.equal(labels.folder, 'um-repositorio-com-um-nome-mesmo-muito-comprido-para-caber');
  assert.equal(labels.folderTip, workdir);
});

test('the folder name reads Windows paths and trailing separators', () => {
  assert.equal(folderName('C:\\Users\\ana\\demo repo'), 'demo repo');
  assert.equal(folderName('/srv/code/app/'), 'app');
});

test('the modes have human labels, each with a line, in the same order', () => {
  assert.deepEqual(MODE_ORDER, ['auto', 'accept_edits', 'plan', 'ask']);
  assert.deepEqual(
    MODE_ORDER.map((m) => MODES[m].label),
    ['Automatic', 'Edits on its own', 'Only plans', 'Asks before editing']
  );
  for (const m of MODE_ORDER) assert.ok(MODES[m].desc.length > 10 && !MODES[m].desc.includes('\n'), `${m} has a one-line explanation`);
});

test("a code task's bar names its model and cost first", () => {
  for (const advanced of [false, true]) assert.deepEqual(codeHeader(advanced, true, true).bar, ['meter', 'changes', 'terminal', 'more']);
  // Its restore points are in Changes; the rest of the menu is the same.
  assert.deepEqual(
    codeHeader(false, true, true).menu,
    codeHeader(false, true).menu.filter((id) => id !== 'points')
  );
});

test('"Asks before editing" is an advanced choice, unless it is the mode in use', () => {
  assert.deepEqual(modeOrder(false, 'auto'), ['auto', 'accept_edits', 'plan']);
  assert.deepEqual(modeOrder(true, 'auto'), MODE_ORDER);
  assert.deepEqual(modeOrder(false, 'ask'), MODE_ORDER);
});
