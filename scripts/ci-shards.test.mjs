/** The journeys CI splits into jobs: run.sh's lists and the workflow's matrix must agree. */
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

const path = (file) => fileURLToPath(new URL(`../${file}`, import.meta.url));
const source = (file) => readFileSync(path(file), 'utf8');

test('every journey is in one CI job, and every list of journeys has its job', () => {
  execFileSync('bash', [path('e2e/user-journeys/run.sh'), 'check-shards']);
  const lists = source('e2e/user-journeys/run.sh').split('\nci_shards=(\n')[1].split('\n)\n')[0].split('\n').length;
  const jobs = [...source('.github/workflows/ci.yml').matchAll(/\{ shard: (\d+), port: \d+ \}/g)];
  assert.deepEqual(
    jobs.map((job) => Number(job[1])),
    Array.from({ length: lists }, (_, i) => i + 1)
  );
});

test('every journey in a CI list can also be run by its name', () => {
  const script = source('e2e/user-journeys/run.sh');
  const listed = script
    .split('\nci_shards=(\n')[1]
    .split('\n)\n')[0]
    .match(/[a-z-]+/g);
  const names = script
    .split('\ncase "$which" in\n')[1]
    .split('\nesac\n')[0]
    .match(/[a-z-]+/g);
  assert.deepEqual(
    listed.filter((name) => !names.includes(name)),
    []
  );
});
