import assert from 'node:assert/strict';
import test from 'node:test';
import type { RoutineOutput } from '../core/generated/ipc';
import {
  activateTodayResult,
  clearTodayResultReturn,
  collapseTodayResults,
  expandTodayResults,
  findTodayRoutineRow,
  TODAY_ROW_KEY,
  TODAY_TOGGLE_KEY,
  todayRecordedOutputViews,
  todayResultFocusKey,
  todayRoutineIdentity,
  todayRoutineIdentityKey,
  TodayResultReadTracker,
  TodayResultsVisitStore,
  type TodayRoutineRow,
} from './today-results-model';

const identity = { agent: 'agent-1', task: 'task-1', chat: 'chat-1', run: 'run-1' };
const otherIdentity = { ...identity, run: 'run-2' };

function row(over: Partial<TodayRoutineRow> = {}): TodayRoutineRow {
  return { source: 'scheduled', agentId: identity.agent, taskId: identity.task, conversationId: identity.chat, routineRunId: identity.run, ...over };
}

function output(id: string, title = id, report = false): RoutineOutput {
  return { artifactId: id, versionId: `version-${id}`, title, report, artifactType: report ? 'document' : 'sheet' };
}

test('Today row identity uses the durable routine and all of agent, task, chat and run', () => {
  assert.deepEqual(todayRoutineIdentity(row()), identity);
  assert.equal(todayRoutineIdentity(row({ source: 'chat' })), null);
  assert.equal(todayRoutineIdentity(row({ agentId: null })), null);
  assert.equal(todayRoutineIdentity(row({ taskId: '' })), null);
  assert.equal(todayRoutineIdentity(row({ conversationId: null })), null);
  assert.equal(todayRoutineIdentity(row({ routineRunId: null })), null);

  const first = row({ routineRunId: 'run-1' });
  const second = row({ routineRunId: 'run-2' });
  assert.notEqual(todayRoutineIdentityKey(todayRoutineIdentity(first)!), todayRoutineIdentityKey(todayRoutineIdentity(second)!));
  assert.equal(findTodayRoutineRow([first, second], identity)?.routineRunId, 'run-1');
  assert.equal(findTodayRoutineRow([first, second], otherIdentity)?.routineRunId, 'run-2');
  assert.equal(findTodayRoutineRow([first], otherIdentity), null);
  assert.equal(findTodayRoutineRow([first, first], identity), null, 'duplicate identity is not a reason to choose a row');
});

test('history entries keep independent expansion and return-focus state', () => {
  const store = new TodayResultsVisitStore();
  const firstEntry = {};
  const secondEntry = {};
  const first = expandTodayResults(identity);
  const second = expandTodayResults(otherIdentity);
  const withReturn = activateTodayResult(first, identity, 'artifact-1:version-1');
  store.set(firstEntry, withReturn);
  store.set(secondEntry, second);

  assert.equal(store.get(firstEntry).expanded?.run, 'run-1');
  assert.equal(store.get(firstEntry).returnTarget?.resultKey, 'artifact-1:version-1');
  assert.equal(store.get(secondEntry).expanded?.run, 'run-2');
  assert.equal(store.get(secondEntry).returnTarget, null);

  store.set(firstEntry, collapseTodayResults());
  assert.equal(store.get(firstEntry).expanded, null);
  assert.equal(store.get(secondEntry).expanded?.run, 'run-2');
  assert.equal(clearTodayResultReturn(first).returnTarget, null);
  assert.equal(first.returnTarget, null, 'state transitions do not mutate the old visit');
  assert.equal(withReturn.returnTarget?.resultKey, 'artifact-1:version-1');
});

test('read tokens reject late responses after identity, visit, or selection changes', () => {
  const tracker = new TodayResultReadTracker();
  const first = tracker.begin(identity, 10);
  assert.equal(tracker.isCurrent(first, identity, 10), true, 'an ordinary redraw keeps the same token current');
  assert.equal(tracker.isCurrent(first, identity, 11), false);

  const second = tracker.begin(otherIdentity, 10);
  assert.equal(tracker.isCurrent(first, identity, 10), false);
  assert.equal(tracker.isCurrent(second, otherIdentity, 10), true);
  assert.equal(tracker.isCurrent(second, identity, 10), false);

  tracker.cancel();
  assert.equal(tracker.isCurrent(second, otherIdentity, 10), false);
});

test('focus recovery uses only the matched row and falls back to its disclosure or row', () => {
  assert.equal(todayResultFocusKey('artifact:version', [TODAY_ROW_KEY, 'report', TODAY_TOGGLE_KEY, 'artifact:version']), 'artifact:version');
  assert.equal(todayResultFocusKey('missing', [TODAY_ROW_KEY, 'report', TODAY_TOGGLE_KEY]), TODAY_TOGGLE_KEY);
  assert.equal(todayResultFocusKey('missing', [TODAY_ROW_KEY, 'report']), TODAY_ROW_KEY);
  assert.equal(todayResultFocusKey('missing', []), null);
});

test('opening from a collapsed row returns to that row without expanding it', () => {
  const opened = activateTodayResult(expandTodayResults(otherIdentity), identity, 'report');
  assert.equal(opened.expanded?.run, 'run-2', 'another expanded row stays as the person left it');
  assert.deepEqual(opened.returnTarget, { identity, resultKey: 'report' });
});

test('Today output views are report-first, stable for equal titles, and retain every result', () => {
  const outputs = [output('file-1', 'Same'), output('report', 'Report', true), output('file-2', 'Same'), output('file-3', 'Third'), output('file-4', 'Fourth'), output('file-5', 'Fifth')];
  const views = todayRecordedOutputViews(outputs);
  assert.ok(views);
  assert.deepEqual(
    views.map((view) => view.output.artifactId),
    ['report', 'file-1', 'file-2', 'file-3', 'file-4', 'file-5']
  );
  assert.deepEqual(
    views.map((view) => view.label),
    ['Report', 'Same (1)', 'Same (2)', 'Third', 'Fourth', 'Fifth']
  );
  assert.equal(views.length, 6, 'Today does not apply the agent bar’s four-item compact limit');
  assert.deepEqual(
    outputs.map((item) => item.artifactId),
    ['file-1', 'report', 'file-2', 'file-3', 'file-4', 'file-5']
  );
  assert.equal(todayRecordedOutputViews(null), null);
  assert.equal(todayRecordedOutputViews([output('one'), output('two', 'Two', true), output('three', 'Three', true)]), null);
});
