import assert from 'node:assert/strict';
import test from 'node:test';
import { merge, noTopics } from './change-topics';
import { changed, subscribe } from './state';
import type { Topics } from './change-topics';

test('merging live topics keeps each chat', () => {
  const t = merge(merge(merge(noTopics(), { live: 'a' }), { live: 'b' }), { live: 'a' });
  assert.equal(t.all, false);
  assert.deepEqual([...t.live].sort(), ['a', 'b']);
});

test('all wins over live', () => {
  const before = merge(merge(noTopics(), { live: 'a' }), 'all');
  assert.equal(before.all, true);
  assert.equal(before.live.size, 0);
  const after = merge(before, { live: 'b' });
  assert.equal(after.all, true);
  assert.equal(after.live.size, 0);
});

test('default changed() is all', () => {
  // The page batches on animation frames; Node has none, so run the frame by hand.
  const frames: (() => void)[] = [];
  const g = globalThis as { requestAnimationFrame?: (f: () => void) => number };
  g.requestAnimationFrame = (f) => frames.push(f);
  const seen: Topics[] = [];
  const stop = subscribe((t) => seen.push({ all: t.all, live: new Set(t.live) }));
  try {
    changed({ live: 'a' });
    changed({ live: 'b' });
    assert.equal(frames.length, 1, 'one frame for both changes');
    frames.shift()!();
    changed({ live: 'a' });
    changed();
    frames.shift()!();
    assert.deepEqual(
      seen.map((t) => ({ all: t.all, live: [...t.live].sort() })),
      [
        { all: false, live: ['a', 'b'] },
        { all: true, live: [] },
      ]
    );
  } finally {
    stop();
    delete g.requestAnimationFrame;
  }
});
