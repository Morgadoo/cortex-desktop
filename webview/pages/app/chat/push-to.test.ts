/** A push only goes on once the person agreed to where it goes, as the backend reads it. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { agreed, CHANGED, shown } from './push-to';

/** A backend whose addresses are `now` at each try. */
function backend(...now: string[][]) {
  const tried: (string[] | null)[] = [];
  const work = async (to: string[] | null) => {
    const at = now[Math.min(tried.length, now.length - 1)]!;
    tried.push(to);
    if (JSON.stringify(to) !== JSON.stringify(at)) throw `[push-to]\n${at.join('\n')}`;
    return 'sent';
  };
  return { tried, work };
}

test('every address is asked about before anything is sent', async () => {
  const { tried, work } = backend(['a.git', 'b.git']);
  const asked: [string[], boolean][] = [];
  const done = await agreed(work, async (now, again) => !!asked.push([now, again]));
  assert.equal(done, 'sent');
  assert.deepEqual(asked, [[['a.git', 'b.git'], false]]);
  assert.deepEqual(tried, [null, ['a.git', 'b.git']]);
});

test('an address that changed is asked about again, and a no sends nothing', async () => {
  const { tried, work } = backend(['a.git'], ['b.git']);
  const asked: [string[], boolean][] = [];
  const done = await agreed(work, async (now, again) => asked.push([now, again]) < 2);
  assert.equal(done, null);
  assert.deepEqual(asked, [
    [['a.git'], false],
    [['b.git'], true],
  ]);
  assert.deepEqual(tried, [null, ['a.git']]);
});

test('any other failure is not a question', async () => {
  const work = () => Promise.reject('no [push-to]');
  const failed = await agreed(work, async () => true).catch((e: unknown) => e);
  assert.equal(failed, 'no [push-to]');
});

test('what is said when the addresses changed is true also after large files went', () => {
  assert.equal(/nothing was sent/i.test(CHANGED), false);
  assert.match(CHANGED, /branch was not sent/);
  assert.match(CHANGED, /large files may already have gone/);
});

test('white space at an end of an address can be seen', () => {
  assert.equal(shown('/srv/a b'), '/srv/a b');
  assert.equal(shown('/srv/a '), '“/srv/a ”');
  assert.equal(shown(' /srv/a'), '“ /srv/a”');
  assert.equal(shown('/srv/a\t'), '“/srv/a\t”');
  // The mark of an address for large files is no part of it.
  assert.equal(shown('\t/srv/a'), '/srv/a');
  assert.equal(shown('\t/srv/a '), '“/srv/a ”');
});
