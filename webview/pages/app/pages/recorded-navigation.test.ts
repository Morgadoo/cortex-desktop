import assert from 'node:assert/strict';
import test from 'node:test';
import type { RoutineResults } from '../core/generated/ipc';
import { recordedOutputsFor } from './recorded-results-model';
import { activateRecordedReport, activateRecordedTarget, type RecordedActivationIo, type RecordedTarget } from './recorded-activation';

const identity = { agent: 'agent-1', task: 'task-1', chat: 'chat-1', run: 'run-1' };
const result = (over: Partial<RoutineResults> = {}): RoutineResults =>
  ({
    kind: 'recorded',
    invocation: {
      agentRun: {
        agentId: 'agent-1',
        agentName: 'Recorded name',
        runId: 'run-1',
        taskId: 'task-1',
        trigger: 'schedule',
        startedAt: '2026-12-17T08:00:00Z',
        endedAt: '2026-12-17T08:01:00Z',
      },
      chatId: 'chat-1',
      model: 'local/original',
      effort: 'fast',
      place: 'computer',
    },
    outputs: [{ artifactId: 'artifact-1', versionId: 'version-1', report: true, title: 'Report', artifactType: 'document' }],
    ...over,
  }) as RoutineResults;

test('recorded metadata must match agent, task, invocation and original chat together', () => {
  assert.equal(recordedOutputsFor(result(), identity)?.length, 1);
  for (const over of [{ agent: 'other' }, { task: 'other' }, { chat: 'other' }, { run: 'other' }]) {
    assert.equal(recordedOutputsFor(result(), { ...identity, ...over }), null);
  }
  assert.equal(recordedOutputsFor(result({ kind: 'unavailable' }), identity), null);
});

function activation(read: (requested: typeof identity, expected?: [string, string]) => RoutineResults | null) {
  let visit = 1;
  const events: string[] = [];
  const opened: RecordedTarget[] = [];
  const io: RecordedActivationIo = {
    visit: () => visit,
    read: async (requested, expected) => {
      events.push(`read:${expected?.join('/') ?? 'any'}`);
      return read(requested, expected);
    },
    navigate: (chat) => {
      events.push(`navigate:${chat}`);
      visit += 1;
    },
    open: async (target, destinationVisit) => {
      opened.push(target);
      events.push(`open:${destinationVisit}`);
      return 'opened';
    },
  };
  return { io, events, opened };
}

test('Report rechecks the exact recorded pair before opening its original chat', async () => {
  const harness = activation(() => result());
  assert.equal(await activateRecordedReport(identity, 1, harness.io), 'opened');
  assert.deepEqual(harness.events, ['read:any', 'read:artifact-1/version-1', 'navigate:chat-1', 'open:2']);
  assert.equal(harness.opened[0]?.artifactId, 'artifact-1');
  assert.equal(harness.opened[0]?.versionId, 'version-1');
  assert.equal(harness.opened[0]?.report, true);
});

test('wrong task, legacy identity and deleted results never navigate or select another document', async () => {
  const wrongTask = result();
  if (wrongTask.kind === 'recorded') wrongTask.invocation.agentRun.taskId = 'another-task';
  const legacy = result();
  if (legacy.kind === 'recorded') delete legacy.invocation.agentRun.taskId;
  for (const recorded of [wrongTask, legacy, result({ kind: 'unavailable' })]) {
    const harness = activation(() => recorded);
    assert.equal(await activateRecordedReport(identity, 1, harness.io), 'unavailable');
    assert.deepEqual(harness.events, ['read:any']);
    assert.equal(harness.opened.length, 0);
  }

  const target: RecordedTarget = { ...identity, artifactId: 'deleted', versionId: 'missing-version', report: true };
  const harness = activation(() => result());
  assert.equal(await activateRecordedTarget(target, 1, harness.io), 'unavailable');
  assert.deepEqual(harness.events, ['read:deleted/missing-version']);
  assert.equal(harness.opened.length, 0);
});

test('a same-title newer document cannot replace the recorded report', async () => {
  const recordedReport = result();
  if (recordedReport.kind !== 'recorded') throw new Error('fixture');
  const report = recordedReport.outputs[0]!;
  const newer = { ...report, artifactId: 'newer-document', versionId: 'newer-version', report: false, title: report.title };
  const harness = activation(() => result({ outputs: [report, newer] }));
  assert.equal(await activateRecordedReport(identity, 1, harness.io), 'opened');
  assert.equal(harness.opened[0]?.artifactId, 'artifact-1');
  assert.equal(harness.opened[0]?.versionId, 'version-1');
});

test('a response from an earlier visit cannot navigate back into the recorded chat', async () => {
  let visit = 1;
  const events: string[] = [];
  const io: RecordedActivationIo = {
    visit: () => visit,
    read: async () => {
      visit += 1;
      return result();
    },
    navigate: (chat) => events.push(`navigate:${chat}`),
    open: async () => {
      events.push('open');
      return 'opened';
    },
  };
  assert.equal(await activateRecordedReport(identity, 1, io), 'left');
  assert.deepEqual(events, []);
});

test('a private result shows its chat and says so, without reading or opening a file', async () => {
  const target: RecordedTarget = { ...identity, artifactId: 'artifact-1', versionId: 'version-1', report: true };
  for (const activate of [(io: RecordedActivationIo) => activateRecordedReport(identity, 1, io), (io: RecordedActivationIo) => activateRecordedTarget(target, 1, io)]) {
    const harness = activation(() => ({ kind: 'private' }));
    assert.equal(await activate(harness.io), 'private');
    assert.equal(harness.events[harness.events.length - 1], 'navigate:chat-1');
    assert.equal(harness.opened.length, 0);
  }
});
