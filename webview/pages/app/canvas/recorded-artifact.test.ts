import assert from 'node:assert/strict';
import test from 'node:test';
import { type Artifact, initialVersionIndex } from './artifact-model';
import { openRecordedVersion, recordedVersionIndex } from './recorded-artifact';

const version = (id: string, content: string) => ({ id, content, author: 'assistant', at: '2026-12-19T10:00:00Z' });
const result: Artifact = {
  id: 'report',
  conversationId: 'birth-chat',
  title: 'Report',
  kind: 'document',
  classification: 'internal',
  versions: [version('v1', 'first'), version('v2', 'recorded'), version('v3', 'later edit')],
};

test('ordinary Library and calendar links still select the head and explicit indices without version IDs', () => {
  const legacy = { ...result, versions: result.versions.map(({ content, at, author }) => ({ content, at, author })) };
  assert.equal(initialVersionIndex(legacy), 2);
  assert.equal(initialVersionIndex(legacy, 0), 0);
  assert.equal(initialVersionIndex(legacy, 3), null);
  assert.equal(initialVersionIndex({ ...legacy, versions: [] }), null);
  assert.equal(recordedVersionIndex(legacy, 'report', 'v2'), null);
});

test('recorded identities match exactly, including the first and current versions', () => {
  assert.equal(recordedVersionIndex(result, 'report', 'v1'), 0);
  assert.equal(recordedVersionIndex({ ...result, classification: 'public' }, 'report', 'v3'), 2);
  assert.equal(recordedVersionIndex(result, 'report', ' v2 '), null);
  assert.equal(recordedVersionIndex({ ...result, versions: [version('v2', 'a'), version('v2', 'b')] }, 'report', 'v2'), null);
});

/** Hold the read and each frame until the test releases them. */
function visit() {
  const state = { current: true, draft: false, panel: true, epoch: 1 };
  const events: string[] = [];
  const frames: (() => void)[] = [];
  let release!: (artifact: Artifact) => void;
  let fail!: (error: Error) => void;
  const read = new Promise<Artifact>((resolve, reject) => {
    release = resolve;
    fail = reject;
  });
  const start = (id = 'report', versionId = 'v2') =>
    openRecordedVersion(id, versionId, {
      current: () => state.current,
      visit: () => state.epoch,
      hasDraft: () => state.draft,
      get: (key) => {
        events.push(`read ${key}`);
        return read;
      },
      onReady: () => events.push('navigate to run-chat'),
      frame: (done) => frames.push(done),
      show: (artifact, index) => {
        if (!state.panel) return false;
        assert.equal(artifact, result);
        events.push(`show ${artifact.versions[index]!.content}`);
        return true;
      },
    });
  return { state, events, frames, release, fail, start };
}

test('one read, synchronous navigation into the run chat, then two frames and the same snapshot at the recorded version', async () => {
  const { events, frames, release, start } = visit();
  const pending = start();
  assert.deepEqual(events, ['read report']);
  release(result);
  await Promise.resolve();
  assert.deepEqual(events, ['read report', 'navigate to run-chat']);
  assert.equal(frames.length, 1);
  frames.shift()!();
  await Promise.resolve();
  assert.equal(frames.length, 1);
  assert.equal(events.length, 2);
  frames.shift()!();
  assert.equal(await pending, 'opened');
  assert.deepEqual(events, ['read report', 'navigate to run-chat', 'show recorded']);
});

test('empty identities, a stale visit or a draft prevent even the first read', async () => {
  const { state, events, start } = visit();
  assert.equal(await start('', 'v2'), 'unavailable');
  assert.equal(await start('report', '  '), 'unavailable');
  state.current = false;
  assert.equal(await start(), 'left');
  state.current = true;
  state.draft = true;
  assert.equal(await start(), 'draft');
  assert.deepEqual(events, []);
});

test('a different artifact, protected content or a missing or ambiguous version never triggers navigation', async () => {
  const invalid: Artifact[] = [
    { ...result, id: 'another' },
    { ...result, classification: 'confidential' },
    { ...result, classification: 'restricted' },
    { ...result, versions: [] },
    { ...result, versions: [version('v3', 'later edit')] },
    { ...result, versions: [...result.versions, version('v2', 'duplicate')] },
  ];
  for (const artifact of invalid) {
    const { events, frames, release, start } = visit();
    const pending = start();
    release(artifact);
    assert.equal(await pending, 'unavailable');
    assert.deepEqual(events, ['read report']);
    assert.equal(frames.length, 0);
  }
});

test('a late read cannot navigate after leaving or starting a draft', async () => {
  for (const [change, outcome] of [
    [{ current: false }, 'left'],
    [{ draft: true }, 'draft'],
  ] as const) {
    const { state, events, release, start } = visit();
    const pending = start();
    Object.assign(state, change);
    release(result);
    assert.equal(await pending, outcome);
    assert.deepEqual(events, ['read report']);
  }
});

test('leaving and returning to the same view is a new visit and cannot show a late read', async () => {
  const { state, events, release, start } = visit();
  const pending = start();
  state.current = false;
  state.epoch += 1;
  state.current = true;
  state.epoch += 1;
  release(result);
  assert.equal(await pending, 'left');
  assert.deepEqual(events, ['read report']);
});

test('a failed read leaves navigation and error reporting to the caller', async () => {
  const { events, fail, start } = visit();
  const pending = start();
  const error = new Error('deleted');
  fail(error);
  assert.equal(await pending.catch((reason) => reason), error);
  assert.deepEqual(events, ['read report']);
});

test('a changed visit, new draft or missing panel during mount prevents display', async () => {
  for (const [change, outcome] of [
    [{ current: false }, 'left'],
    [{ draft: true }, 'draft'],
    [{ panel: false }, 'unavailable'],
  ] as const) {
    const { state, events, frames, release, start } = visit();
    const pending = start();
    release(result);
    await Promise.resolve();
    frames.shift()!();
    Object.assign(state, change);
    frames.shift()!();
    assert.equal(await pending, outcome);
    assert.deepEqual(events, ['read report', 'navigate to run-chat']);
  }
});
