import test from 'node:test';
import assert from 'node:assert/strict';
import { byTag, installFakeDom } from '../../../../testing/fake-dom';
import { searchKeyGuide } from './search-key-guide';

test('the guide contacts nothing until a button is pressed, and asks for a key first', () => {
  installFakeDom();
  let saved = 0;
  const guide = searchKeyGuide(() => saved++);
  assert.match(guide.textContent ?? '', /at the time of writing/);
  const use = byTag(guide, 'button').find((b) => /Test and use/.test(b.textContent ?? ''))!;
  // The fake field has no value of its own, as an empty one in the window.
  Object.assign(byTag(guide, 'input')[0]!, { value: '' });
  use.fire('click');
  assert.match(guide.textContent ?? '', /Paste the key first/);
  assert.equal(saved, 0);
});
