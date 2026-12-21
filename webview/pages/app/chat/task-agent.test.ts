/**
 * What a task's row says about the external agents that ran in it: what they reported, never a
 * figure they did not.
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import { defaultAgent, externalModel, repositoryAgent, runByHint, usageParts } from './task-agent';

test('repository defaults survive reload, stay isolated and fall back safely while unavailable', (t) => {
  const saved = new Map<string, string>();
  const g = globalThis as { localStorage?: unknown };
  const before = g.localStorage;
  t.after(() => {
    g.localStorage = before;
  });
  g.localStorage = {
    getItem: (key: string) => saved.get(key) ?? null,
    setItem: (key: string, value: string) => saved.set(key, value),
    removeItem: (key: string) => saved.delete(key),
  };
  const agents = [{ reference: 'agentcli/other' }, { reference: 'acp/example' }];
  repositoryAgent('first').set('acp/example');
  assert.equal(repositoryAgent('first').get(), 'acp/example');
  assert.equal(defaultAgent('second', agents), null);
  assert.equal(defaultAgent('first', agents.slice(0, 1)), null);
  assert.equal(defaultAgent('first', []), null);
  assert.equal(defaultAgent('first', agents), 'acp/example');
  repositoryAgent('first').set(null);
  assert.equal(defaultAgent('first', agents), null);
});

test('Run by describes the Cortex sandbox or the selected external agent’s permissions', () => {
  assert.equal(runByHint(''), 'Cortex works in the task in its own sandbox, with your approval mode.');
  assert.equal(runByHint('acp/example'), 'An external agent works in the task with its own tools and permissions.');
});

test('a task whose agent reported nothing says the cost is unknown', () => {
  assert.deepEqual(usageParts({ runs: 2, unmeasured: 2, tokens: null, costs: [] }), ['cost unknown']);
});

test('reported costs and tokens are shown, with the runs that reported nothing', () => {
  const parts = usageParts({ runs: 3, unmeasured: 1, tokens: 2000, costs: [{ amount: 0.05, currency: 'USD' }] });
  assert.equal(parts.length, 3);
  assert.match(parts[0]!, /0[.,]05/);
  assert.match(parts[1]!, /^2[,. ]?000 tokens$/);
  assert.equal(parts[2], 'One run not measured');
});

test('tokens without money still leave the cost unknown', () => {
  assert.deepEqual(usageParts({ runs: 1, unmeasured: 0, tokens: 37, costs: [] }), ['cost unknown', '37 tokens']);
});

test('only external agent references select a harness other than Cortex', () => {
  assert.equal(externalModel('acp/opencode'), 'acp/opencode');
  assert.equal(externalModel('agentcli/vibe'), 'agentcli/vibe');
  assert.equal(externalModel('local/model'), null);
  assert.equal(externalModel(null), null);
});
