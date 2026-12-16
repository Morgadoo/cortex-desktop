import assert from 'node:assert/strict';
import test from 'node:test';
import { percentile, quarterGrowth, spread } from './perf';

test('percentiles of frame times', () => {
  const ten = [5, 1, 9, 3, 7, 2, 8, 4, 10, 6];
  // Nearest rank: the p50 of 10 values is the 5th smallest, the p95 the 10th.
  assert.equal(percentile(ten, 0.5), 5);
  assert.equal(percentile(ten, 0.95), 10);
  assert.equal(percentile(ten, 0), 1);
  assert.equal(percentile([], 0.5), 0);
  assert.deepEqual(spread(ten), { p50: 5, p95: 10, max: 10 });
  // The input is left in its order: frames are compared by position too.
  assert.deepEqual(ten.slice(0, 3), [5, 1, 9]);
  const hundred = Array.from({ length: 100 }, (_, i) => i + 1);
  assert.equal(percentile(hundred, 0.95), 95);
});

test('quarter growth ratio', () => {
  // Flat frames: no growth.
  assert.deepEqual(quarterGrowth([2, 2, 2, 2, 2, 2, 2, 2]), { first: 2, last: 2, ratio: 1 });
  // Frames that get slower as the answer grows.
  const growing = Array.from({ length: 1000 }, (_, i) => 1 + i / 100);
  const g = quarterGrowth(growing);
  assert.ok(g.ratio > 2.5 && g.ratio < 3.5, String(g.ratio));
  assert.equal(g.first, percentile(growing.slice(0, 250), 0.95));
  assert.equal(quarterGrowth([]).ratio, 0);
});
