/** Project identity is independent of labels, list position and later ownership changes. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { otherRuns, grouped, noProject, projectLabel, projectRuns, projectTargets, ownerOf, matchesScope } from './project-owners';
import type { Project, Repo, ConversationSummary } from './generated/ipc';
import { back, navigate, state } from './state';
import { matches } from './chat-organisation';

const projects = [
  { id: 'one', name: 'Same', icon: 'A', repoIds: ['site', 'api'], agentIds: ['dev'] },
  { id: 'two', name: 'Same', icon: 'B', repoIds: [], agentIds: [] },
] as Project[];
const repos = ['site', 'api', 'other'].map((id) => ({ id, name: 'Same' })) as Repo[];
test('only a single linked repository is preselected', () => {
  assert.deepEqual(projectTargets(projects[1]!, repos), { choices: [], selected: '' });
  assert.deepEqual(projectTargets(projects[0]!, repos), { choices: repos.slice(0, 2), selected: '' });
  assert.equal(projectTargets({ repoIds: ['api'] }, repos).selected, 'api');
  assert.equal(ownerOf('repoIds', 'api', projects)?.id, 'one');
  assert.notEqual(projectLabel(projects[0], projects), projectLabel(projects[1], projects));
});
test('standalone repositories and loose sessions remain visible under No project', () => {
  assert.deepEqual(grouped(repos, 'repoIds', noProject, projects), [[undefined, [repos[2]]]]);
  assert.equal(matchesScope(null, noProject), true);
  assert.equal(matchesScope(null, 'one'), false);
  assert.deepEqual(grouped(repos, 'repoIds', 'two', projects), []);
});
test('a change of owner does not move attributed history', () => {
  const chats = [{ id: 'chat', agentId: 'dev', runStart: { attribution: { projectId: 'two' } } }] as ConversationSummary[];
  assert.deepEqual(projectRuns(projects[0]!, chats), []);
  assert.deepEqual(projectRuns(projects[1]!, chats), chats);
});
test('chat groups respect run attribution unless the chat has an explicit assignment', () => {
  const run = { id: 'run', projectId: null, runStart: { attribution: { projectId: 'one' } } } as ConversationSummary;
  const membership = { run: 'group' };
  assert.ok(matches(run, 'one', '', 'group', membership));
  assert.ok(!matches(run, 'one', '', null, membership));
  assert.ok(!matches(run, null, '', 'group', membership));
  assert.ok(matches({ ...run, projectId: 'two' }, 'two', '', 'group', membership));
});
test('Back returns to the exact filtered list in either pillar', () => {
  globalThis.requestAnimationFrame ??= () => 0;
  navigate({ kind: 'home', code: true, scope: 'one' });
  navigate({ kind: 'board', repoId: 'api' });
  back();
  assert.deepEqual(state.view, { kind: 'home', code: true, scope: 'one' });
  navigate({ kind: 'page', page: 'agents', scope: noProject });
  navigate({ kind: 'agent', id: 'dev' });
  back();
  assert.deepEqual(state.view, { kind: 'page', page: 'agents', scope: noProject });
});
test('opening an agent captures the owner before the user writes a draft', () => {
  globalThis.requestAnimationFrame ??= () => 0;
  state.projects = projects;
  navigate({ kind: 'home', agentId: 'dev' });
  state.projects = [];
  assert.deepEqual(state.view, { kind: 'home', agentId: 'dev', projectId: 'one' });
});

test('agent grouping follows project ownership and the same chat appears only once', () => {
  const agent = { id: 'dev', projectIds: ['two'] };
  assert.deepEqual(grouped([agent], 'agentIds', undefined, projects), [[projects[0], [agent]]]);
  const runs = [{ id: 'a' }, { id: 'b' }, { id: 'c', codeTaskId: 'task' }] as ConversationSummary[];
  assert.deepEqual(otherRuns(runs, [{ ...runs[0]! }]), [runs[1]]);
});
