import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { cwd } from 'node:process';
import test from 'node:test';
import type { FolderLine } from '../core/generated/ipc';
import { counted, planRows } from './folder-plan';
import { CHANGED_SINCE, REFUSALS } from './folder-refusals';

const line = (path: string, change: FolderLine['change'], more: Partial<FolderLine> = {}): FolderLine => ({ path, change, otherName: null, doubt: null, seen: `${path}-seen`, ...more });

test('a renamed file is one row, and picking it sends both names', () => {
  const { sure, doubtful } = planRows([line('new.txt', 'movedAway', { otherName: 'old.txt' }), line('old.txt', 'renamed', { otherName: 'new.txt', seen: '' })]);
  assert.equal(doubtful.length, 0);
  assert.equal(sure.length, 1);
  assert.deepEqual([sure[0]!.path, sure[0]!.to], ['new.txt', 'old.txt']);
  assert.deepEqual(sure[0]!.picks.map((p) => p.path).sort(), ['new.txt', 'old.txt']);
  assert.equal(counted(sure).renamed, 1);
});

test('a doubt about either name keeps a renamed file from being picked', () => {
  const doubt = { kind: 'changed' } as const;
  const { sure, doubtful } = planRows([line('new.txt', 'movedAway', { otherName: 'old.txt', doubt }), line('old.txt', 'renamed', { otherName: 'new.txt' })]);
  assert.equal(sure.length, 0);
  assert.deepEqual(doubtful[0]!.doubt, doubt);
});

test('what was not kept is named and never picked, and the rest is counted by what happens to it', () => {
  const rows = planRows([line('big.iso', 'lost'), line('a', 'restored'), line('b', 'returned'), line('c', 'removed'), line('d', 'removed'), line('mine', 'restored', { doubt: { kind: 'notKnown' } })]);
  assert.deepEqual(rows.lost, ['big.iso']);
  assert.deepEqual(counted(rows.sure), { restored: 1, returned: 1, removed: 2, renamed: 0 });
  assert.equal(rows.doubtful.length, 1);
});

test('the refusals the page translates are what the app says', () => {
  const src = join(cwd(), 'src-tauri', 'src', 'chat');
  const said = readFileSync(join(src, 'toolkit', 'folder_points', 'request.rs'), 'utf8') + readFileSync(join(src, 'commands', 'folder_points_commands.rs'), 'utf8');
  for (const text of REFUSALS) assert.ok(said.includes(`"${text}"`), text);
  assert.ok(REFUSALS.includes(CHANGED_SINCE));
});
