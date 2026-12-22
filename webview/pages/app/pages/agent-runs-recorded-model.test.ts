import assert from 'node:assert/strict';
import test from 'node:test';
import type { Invocation, RoutineOutput, RoutineResults } from '../core/generated/ipc';
import {
  AgentRecordedVisitStore,
  agentRecordedFocusKey,
  agentRecordedToggleKey,
  clearAgentRecordedReturn,
  emptyAgentRecordedVisit,
  groupRecordedAgentRuns,
  recordedAgentRuns,
  rememberAgentRecordedActivation,
  toggleAgentRecordedRun,
} from './agent-runs-recorded-model';

const chats = [
  { id: 'chat-1', confidential: false },
  { id: 'chat-2', confidential: false },
  { id: 'private', confidential: true },
];

function output(id: string, title = id, report = false): RoutineOutput {
  return { artifactId: id, versionId: `version-${id}`, report, title, artifactType: report ? 'document' : 'sheet' };
}

interface ResultOptions {
  agent?: string;
  task?: string;
  chat?: string;
  run?: string;
  outputs?: RoutineOutput[];
  startedAt?: string;
  agentName?: string;
  model?: string;
  effort?: Invocation['effort'];
  place?: Invocation['place'];
}

function recorded(options: ResultOptions = {}): RoutineResults {
  return {
    kind: 'recorded',
    invocation: {
      agentRun: {
        agentId: options.agent ?? 'agent-1',
        agentName: options.agentName ?? 'Recorded agent',
        runId: options.run ?? 'run-1',
        taskId: options.task ?? 'task-1',
        trigger: 'schedule',
        startedAt: options.startedAt ?? '2026-12-20T10:00:00Z',
        endedAt: '2026-12-20T10:01:00Z',
      },
      chatId: options.chat ?? 'chat-1',
      model: options.model ?? 'local/original',
      effort: options.effort ?? 'fast',
      place: options.place ?? 'computer',
    },
    outputs: options.outputs ?? [output('report', 'Report', true)],
  };
}

test('recorded bars keep report first, stable equal-title labels and only four compact outputs', () => {
  const result = recorded({
    outputs: [output('file-0', 'File 0'), output('report', 'Report', true), output('same-a', 'Same'), output('file-1', 'File 1'), output('same-b', 'Same'), output('file-2', 'File 2')],
  });
  const runs = recordedAgentRuns('agent-1', chats, [result]);
  assert.equal(runs.length, 1);
  const run = runs[0]!;
  assert.deepEqual(
    run.outputs.map((view) => view.output.artifactId),
    ['report', 'file-0', 'same-a', 'file-1', 'same-b', 'file-2']
  );
  assert.deepEqual(
    run.outputs.map((view) => view.label),
    ['Report', 'File 0', 'Same (1)', 'File 1', 'Same (2)', 'File 2']
  );
  assert.equal(run.compact.shown.length, 4);
  assert.deepEqual(
    run.compact.more.map((view) => view.output.artifactId),
    ['same-b', 'file-2']
  );
});

test('invocations in one chat stay separate and filtering uses the full durable identity', () => {
  const first = recorded({ run: 'run-1', task: 'task-1', startedAt: '2026-12-20T10:00:00Z' });
  const second = recorded({ run: 'run-2', task: 'task-1', startedAt: '2026-12-21T10:00:00Z' });
  const otherTask = recorded({ run: 'run-1', task: 'task-2', startedAt: '2026-12-19T10:00:00Z' });
  const otherChat = recorded({ run: 'run-3', chat: 'chat-2' });
  const outside = recorded({ run: 'run-4', chat: 'not-visible' });
  const otherAgent = recorded({ agent: 'another-agent', run: 'run-5' });
  const legacy = recorded({ run: 'legacy' });
  if (legacy.kind === 'recorded') delete legacy.invocation.agentRun.taskId;
  const groups = groupRecordedAgentRuns('agent-1', chats, [first, second, otherTask, otherChat, outside, otherAgent, legacy, { kind: 'unavailable' }]);

  assert.equal(groups[0]!.runs.length, 3);
  assert.equal(new Set(groups[0]!.runs.map((run) => run.key)).size, 3);
  assert.deepEqual(
    groups[0]!.runs.map((run) => run.identity.runId),
    ['run-2', 'run-1', 'run-1']
  );
  assert.equal(groups[1]!.runs.length, 1);
  assert.equal(groups[2]!.runs.length, 0);
});

test('private and unavailable metadata never expose output titles', () => {
  const secret = recorded({ chat: 'private', outputs: [output('secret', 'Secret title', true)] });
  const groups = groupRecordedAgentRuns('agent-1', chats, [secret, { kind: 'unavailable' }]);
  assert.deepEqual(groups[2], { chatId: 'private', runs: [] });
  assert.equal(JSON.stringify(groups).includes('Secret title'), false);
});

test('starting details come from the invocation and agentRun snapshot, not current settings', () => {
  const currentAgent = { id: 'agent-1', model: 'current/model', think: false, machine: undefined };
  const runs = recordedAgentRuns(currentAgent.id, chats, [
    recorded({
      agentName: 'Name at run time',
      startedAt: '2026-12-18T08:00:00Z',
      model: 'local/original',
      effort: 'deep',
      place: 'worktree',
    }),
  ]);
  assert.equal(runs.length, 1);
  const start = runs[0]!.start;
  assert.equal(start.agentRun.agentName, 'Name at run time');
  assert.equal(start.agentRun.startedAt, '2026-12-18T08:00:00Z');
  assert.equal(start.model, 'local/original');
  assert.equal(start.effort, 'deep');
  assert.equal(start.place, 'worktree');
  assert.notEqual(start.model, currentAgent.model);
});

test('contradictory copies of one full identity are not arbitrarily selected', () => {
  const first = recorded({ outputs: [output('report', 'First report', true)] });
  const second = recorded({ outputs: [output('report', 'Second report', true)] });
  assert.deepEqual(recordedAgentRuns('agent-1', chats, [first, second]), []);
});

test('only the bounded set of twelve visible chats is joined', () => {
  const many = Array.from({ length: 13 }, (_, index) => ({ id: `chat-${index}`, confidential: false }));
  const results = many.map((chat, index) => recorded({ chat: chat.id, run: `run-${index}` }));
  const groups = groupRecordedAgentRuns('agent-1', many, results);
  assert.equal(groups.length, 12);
  assert.equal(
    groups.some((group) => group.chatId === 'chat-12'),
    false
  );
  assert.equal(groups.flatMap((group) => group.runs).length, 12);
});

test('agent history entries keep independent expansion and exact return controls', () => {
  const store = new AgentRecordedVisitStore();
  const firstEntry = {};
  const secondEntry = {};
  const first = toggleAgentRecordedRun(store.get(firstEntry), 'run-1');
  const second = toggleAgentRecordedRun(store.get(secondEntry), 'run-2');
  store.set(firstEntry, first);
  store.set(secondEntry, second);
  const withReturn = rememberAgentRecordedActivation(first, 'run-1', 'chat-1', 'artifact-1:version-1');
  store.set(firstEntry, withReturn);

  assert.deepEqual(store.get(firstEntry).expanded, ['run-1']);
  assert.deepEqual(store.get(secondEntry).expanded, ['run-2']);
  assert.deepEqual(store.get(firstEntry).returnTarget, { runKey: 'run-1', chatId: 'chat-1', resultKey: 'artifact-1:version-1' });
  assert.equal(store.get(secondEntry).returnTarget, null);
  assert.deepEqual(rememberAgentRecordedActivation(emptyAgentRecordedVisit(), 'run-1', 'chat-1', 'artifact-1:version-1').expanded, [], 'a compact output activation does not force expansion');
  assert.deepEqual(toggleAgentRecordedRun(withReturn, 'run-1'), { expanded: [], returnTarget: null });
  assert.equal(clearAgentRecordedReturn(withReturn).returnTarget, null);
  assert.equal(withReturn.returnTarget?.resultKey, 'artifact-1:version-1', 'transitions do not mutate the old visit');
});

test('agent focus recovery uses only the requested run and falls back to its disclosure', () => {
  const toggle = agentRecordedToggleKey('run-1');
  assert.equal(agentRecordedFocusKey('artifact:version', ['artifact:version', toggle], toggle), 'artifact:version');
  assert.equal(agentRecordedFocusKey('missing', ['artifact:version', toggle], toggle), toggle);
  assert.equal(agentRecordedFocusKey('missing', ['artifact:version'], toggle), null);
  assert.equal(agentRecordedFocusKey('missing', ['other-run:more'], toggle), null);
});
