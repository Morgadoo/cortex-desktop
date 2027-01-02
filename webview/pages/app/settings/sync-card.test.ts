/** The sync card says what was set aside, what did not sync and which files are not Cortex's. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { byTag, installFakeDom } from '../../../testing/fake-dom';

installFakeDom();
const quiet = { folder: '/sync', everyMinutes: 5, lastSync: null, lastTotals: null, lastLinks: [], lastKept: [], lastExtra: [], lastUnread: [], lastDamaged: [], lastMended: [], lastErrors: [], hasPassphrase: true };
let view: object = quiet;
const asked: string[] = [];
const invoke = async (name: string) => {
  asked.push(name);
  return name === 'chat_sync_settings' ? view : null;
};
Object.assign(globalThis, { window: { __TAURI__: { core: { invoke } }, setTimeout, addEventListener: () => undefined } });
const { syncCard } = await import('./profile');

const drawn = async (now: object) => {
  view = { ...quiet, ...now };
  const card = syncCard();
  await new Promise((done) => setTimeout(done, 5));
  return card;
};

test('files that were set aside are named, and their folder opens', async () => {
  const names = ['Trip (2)', 'chat/sync-kept/0123456789ab/chat/memories.json', 'chat/sync-kept/artifacts/0123456789ab/chat/artifact-store/a/manifest.json', ...Array.from({ length: 4 }, (_, n) => `chat/sync-kept/a/${n}.json`)];
  const card = await drawn({ lastKept: names });
  assert.match(card.textContent!, /Trip \(2\), Memories, Artifacts, chat\/sync-kept\/a\/0\.json, chat\/sync-kept\/a\/1\.json \+2/);
  const open = byTag(card, 'button').find((b) => b.textContent === 'Open the folder')!;
  open.fire('click');
  assert.ok(asked.includes('chat_open_sync_kept'));
  // A second chat is in the list of chats, not in that folder.
  assert.ok(!/Open the folder/.test((await drawn({ lastKept: ['Trip (2)'] })).textContent!));
});

test('what did not sync and other files say why', async () => {
  const card = await drawn({ lastErrors: ['chat/memories.json: disk full: 0 left', 'skills/trip/SKILL.md: gone', 'the sync folder: not there'], lastExtra: ['x (copy).cortex'] });
  assert.match(card.textContent!, /Some things did not sync:Memories: disk full: 0 leftSkills: gonethe sync folder: not there/);
  // A failure comes before the notes, and looks like one.
  assert.match(card.textContent!, /did not sync.*is not one of Cortex’s/);
  assert.equal(byTag(card, 'div').filter((e) => e.className === 'error-card').length, 1);
  assert.match(card.textContent!, /1 file in the sync folder is not one of Cortex’s.*x \(copy\)\.cortex/);
  assert.ok(!/did not sync|not one of/.test((await drawn({})).textContent!));
});

test('a limit that stopped the sync is said in the language of the window', async () => {
  const one = 'This file in the sync folder is too large, so nothing was synced. Nothing was changed or deleted. It may be damaged: your sync service may have an earlier version.';
  const all = 'The sync folder holds more than 4 GB, which is more than Cortex can sync. Nothing was changed or deleted. To go on, remove what you no longer need on each computer and choose an empty sync folder.';
  const card = await drawn({ lastErrors: [`0a1b.cortex: ${one}`, all] });
  const spans = byTag(card, 'span').filter((s) => [one, all].includes(s.textContent!));
  assert.equal(spans.length, 2);
  assert.ok(spans.every((s) => !s.className.includes('no-translate')));
  assert.ok(byTag(card, 'span').some((s) => s.textContent === '0a1b.cortex: ' && s.className.includes('no-translate')));
});

test('an artifact that holds back deletions is named', async () => {
  const card = await drawn({ lastUnread: ['Plan'] });
  assert.match(card.textContent!, /could not read all of 1 artifact: Plan\. Until it can/);
  assert.ok(!/could not read all of/.test((await drawn({})).textContent!));
});

test('the last sync is said from its counts, and with the time alone where there are none', async () => {
  const lastSync = '2026-12-31T10:00:00Z';
  const lastTotals = { sent: 2, received: 1, deleted: 0, conflicts: 0, errors: 0 };
  assert.match((await drawn({ lastSync, lastTotals })).textContent!, /Last sync [^:]+:\d\d[^:]*: 2 sent · 1 received/);
  const before = byTag(await drawn({ lastSync, lastReport: '2 sent, 1 received.' }), 'p').find((p) => /Last sync/.test(p.textContent!))!;
  assert.match(before.textContent!, /^Last sync .*\d\d( [AP]M)?$/);
});

test('a damaged list is named in plain words, left or replaced by a good one', async () => {
  const left = await drawn({ lastDamaged: ['chat/knowledge.json', 'chat/canvases/confidential-memories.json'] });
  assert.match(left.textContent!, /Damaged on this device: Pages, Confidential memories.*not sent/);
  assert.ok(!/copy from your other devices/.test(left.textContent!));
  const mended = await drawn({ lastMended: ['chat/sync-kept/0123456789ab/chat/canvases/confidential-knowledge.json'] });
  assert.match(mended.textContent!, /copy from your other devices is in use.*set aside: Confidential pages/);
  assert.ok(byTag(mended, 'button').some((b) => b.textContent === 'Open the folder'));
  assert.ok(!/amaged/.test((await drawn({})).textContent!));
});
