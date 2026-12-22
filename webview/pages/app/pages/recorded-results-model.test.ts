import assert from 'node:assert/strict';
import test from 'node:test';
import type { Invocation, RoutineOutput, RoutineResults } from '../core/generated/ipc';
import {
  COMPACT_ROUTINE_OUTPUT_LIMIT,
  labelRoutineOutputs,
  matchesRoutineIdentity,
  recordedRoutineForIdentity,
  recordedRoutineOutputViews,
  recordedRoutineOutputs,
  reportFirstRoutineOutputs,
  splitCompactRoutineOutputs,
  uniqueRoutineReport,
  type RoutineIdentity,
} from './recorded-results-model';

const expected: RoutineIdentity = { agentId: 'agent', taskId: 'task', chatId: 'chat', runId: 'run' };

function invocation(over: Partial<Invocation> = {}): Invocation {
  return {
    agentRun: {
      agentId: 'agent',
      agentName: 'Agent',
      runId: 'run',
      taskId: 'task',
      trigger: 'manual',
      startedAt: '2026-12-20T10:00:00Z',
      endedAt: '2026-12-20T10:01:00Z',
    },
    chatId: 'chat',
    model: 'local/model',
    effort: 'fast',
    place: 'computer',
    ...over,
  };
}

function output(id: string, title = id, report = false): RoutineOutput {
  return {
    artifactId: id,
    versionId: `version-${id}`,
    report,
    title,
    artifactType: report ? 'document' : 'sheet',
  };
}

function recorded(outputs: RoutineOutput[], recordedInvocation = invocation()): RoutineResults {
  return { kind: 'recorded', invocation: recordedInvocation, outputs };
}

test('identity matching requires the exact agent, task, chat and run, not a name or live attempt', () => {
  assert.equal(matchesRoutineIdentity(invocation(), expected), true);

  const wrongAgent = invocation();
  wrongAgent.agentRun.agentId = 'another-agent';
  const wrongTask = invocation();
  wrongTask.agentRun.taskId = 'another-task';
  const wrongChat = invocation({ chatId: 'another-chat' });
  const wrongRun = invocation();
  wrongRun.agentRun.runId = 'another-run';
  for (const candidate of [wrongAgent, wrongTask, wrongChat, wrongRun]) {
    assert.equal(matchesRoutineIdentity(candidate, expected), false);
  }

  const renamed = invocation();
  renamed.agentRun.agentName = 'A new name';
  assert.equal(matchesRoutineIdentity(renamed, expected), true);
  const legacy = invocation();
  delete legacy.agentRun.taskId;
  assert.equal(matchesRoutineIdentity(legacy, expected), false);
  assert.equal(matchesRoutineIdentity(invocation(), { ...expected, chatId: '' }), false);
  assert.equal(matchesRoutineIdentity(undefined, expected), false);
});

test('only the unique output.report selects the report and report-first order is stable', () => {
  const first = output('first');
  const report = output('report', 'Report', true);
  const manualDocument = output('manual', 'Manual document');
  manualDocument.artifactType = 'document';
  const last = output('last');
  const outputs = [first, report, manualDocument, last];

  assert.equal(uniqueRoutineReport(outputs), report);
  assert.deepEqual(
    reportFirstRoutineOutputs(outputs)?.map((item) => item.artifactId),
    ['report', 'first', 'manual', 'last']
  );
  assert.deepEqual(
    outputs.map((item) => item.artifactId),
    ['first', 'report', 'manual', 'last']
  );
  assert.equal(uniqueRoutineReport([first, manualDocument]), null);
  assert.equal(uniqueRoutineReport([report, output('other-report', 'Other report', true)]), null);
  assert.equal(reportFirstRoutineOutputs([first, manualDocument]), null);
});

test('unavailable, legacy and mismatched results never fall back to another output set', () => {
  const valid = recorded([output('file'), output('report', 'Report', true)]);
  assert.equal(recordedRoutineForIdentity(valid, expected)?.invocation.chatId, 'chat');
  assert.deepEqual(
    recordedRoutineOutputs(valid, expected)?.map((item) => item.artifactId),
    ['report', 'file']
  );

  assert.equal(recordedRoutineForIdentity({ kind: 'unavailable' }, expected), null);
  assert.equal(recordedRoutineForIdentity(undefined, expected), null);
  assert.equal(recordedRoutineOutputs({ kind: 'unavailable' }, expected), null);
  assert.equal(recordedRoutineOutputViews({ kind: 'unavailable' }, expected), null);

  const wrongTask = invocation();
  wrongTask.agentRun.taskId = 'another-task';
  assert.equal(recordedRoutineOutputs(recorded([output('file'), output('report', 'Report', true)], wrongTask), expected), null);
  const wrongChat = invocation({ chatId: 'another-chat' });
  assert.equal(recordedRoutineOutputs(recorded([output('file'), output('report', 'Report', true)], wrongChat), expected), null);
  const wrongRun = invocation();
  wrongRun.agentRun.runId = 'another-run';
  assert.equal(recordedRoutineOutputs(recorded([output('file'), output('report', 'Report', true)], wrongRun), expected), null);

  const legacy = invocation();
  delete legacy.agentRun.taskId;
  assert.equal(recordedRoutineForIdentity(recorded([output('report', 'Report', true)], legacy), expected), null);
});

test('equal titles get distinct stable numeric labels in display order', () => {
  const outputs = [output('same-a', 'Same'), output('report', 'Report', true), output('unique', 'Unique'), output('same-b', 'Same'), output('same-c', 'Same')];
  const views = recordedRoutineOutputViews(recorded(outputs), expected);
  assert.ok(views);
  assert.deepEqual(
    views.map((view) => view.output.artifactId),
    ['report', 'same-a', 'unique', 'same-b', 'same-c']
  );
  assert.deepEqual(
    views.map((view) => view.label),
    ['Report', 'Same (1)', 'Unique', 'Same (2)', 'Same (3)']
  );
  assert.deepEqual(
    views.map((view) => view.ordinal),
    [null, 1, null, 2, 3]
  );
  assert.equal(new Set(views.map((view) => view.label)).size, views.length);

  const unique = labelRoutineOutputs([output('one', 'One'), output('two', 'Two')]);
  assert.deepEqual(
    unique.map((view) => [view.label, view.ordinal]),
    [
      ['One', null],
      ['Two', null],
    ]
  );
});

test('the compact split keeps four items and reveals the rest without renumbering labels', () => {
  assert.equal(COMPACT_ROUTINE_OUTPUT_LIMIT, 4);
  assert.deepEqual(splitCompactRoutineOutputs([1, 2, 3, 4]), { shown: [1, 2, 3, 4], more: [] });
  assert.deepEqual(splitCompactRoutineOutputs([1, 2, 3, 4, 5, 6]), { shown: [1, 2, 3, 4], more: [5, 6] });

  const report = output('report', 'Report', true);
  const files = Array.from({ length: 6 }, (_, index) => output(`file-${index}`, index === 2 || index === 4 ? 'Same' : `File ${index}`));
  const ordered = reportFirstRoutineOutputs([...files, report]);
  assert.ok(ordered);
  const views = labelRoutineOutputs(ordered);
  const split = splitCompactRoutineOutputs(views);
  assert.equal(split.shown.length, 4);
  assert.equal(split.more.length, 3);
  assert.deepEqual(
    split.shown.map((view) => view.output.artifactId),
    ['report', 'file-0', 'file-1', 'file-2']
  );
  assert.deepEqual(
    split.more.map((view) => view.output.artifactId),
    ['file-3', 'file-4', 'file-5']
  );
  assert.deepEqual(
    split.more.map((view) => view.label),
    ['File 3', 'Same (2)', 'File 5']
  );
  assert.deepEqual(
    split.more.map((view) => view.ordinal),
    [null, 2, null]
  );
});
