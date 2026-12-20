/** An agent's state and spend at a glance (U2-08, U2-17). */
import assert from 'node:assert/strict';
import test from 'node:test';
import type { Agent, AgentSpend, Task } from '../core/api';
import { agentState, missingRequirements, spendLabel, spendNote, spentValue } from './agent-status';

test('only missing agent connections get a fix, once per connection', () => {
  const ready = { email: false, calendar: true, files: false, web: true };
  assert.deepEqual(missingRequirements({ ...agent, tools: ['email', 'email__send_email', 'calendar_events', 'filesystem'] }, ready), ['email', 'files']);
  assert.deepEqual(missingRequirements({ ...agent, tools: ['email'] }, { ...ready, email: true }), []);
});

const agent = { id: 'brief', name: 'Resumo da manhã', monthlyBudget: null } as Agent;
const task = (over: Partial<Task>): Task => ({ id: 't', agentId: 'brief', enabled: true, nextRun: null, ...over }) as Task;
const NOW = new Date('2026-12-17T20:00:00');

test('an agent with scheduled tasks is scheduled, with its next run, never "Idle"', () => {
  const tomorrow = new Date('2026-12-18T09:00:00').toISOString();
  const later = new Date('2026-12-19T09:00:00').toISOString();
  const state = agentState(agent, false, [task({ id: 'a', nextRun: later }), task({ id: 'b', nextRun: tomorrow })], NOW);
  assert.equal(state.kind, 'scheduled');
  // The time follows the system's locale: 09:00, or 09:00 AM on a 12-hour one (CI).
  assert.match(state.next ?? '', /^Tomorrow at 0?9:00/);
  // A feed or folder trigger has no time: still scheduled.
  assert.deepEqual(agentState(agent, false, [task({})], NOW), { kind: 'scheduled', next: null });
  // Paused tasks and other agents' do not count; working wins.
  assert.equal(agentState(agent, false, [task({ enabled: false }), task({ agentId: 'other' })], NOW).kind, 'ready');
  assert.equal(agentState(agent, true, [task({ nextRun: tomorrow })], NOW).kind, 'working');
});

test('a paid model with no known price is "cost unknown", never "$0"', () => {
  const spend = (cost: number, unpricedTokens: number): AgentSpend => ({ runs: 3, tokens: 134_000, cost, unpricedTokens, estimatedCost: 0 });
  assert.equal(spentValue(spend(0, 134_000)), 'Cost unknown');
  assert.equal(spentValue(spend(1.5, 10_000)), '≥ $1.50');
  assert.equal(spentValue(spend(1.5, 0)), '$1.50');
  // Only models on this computer: free, and $0 is the truth.
  assert.equal(spentValue(spend(0, 0)), '$0');
  assert.equal(spendLabel(spend(0, 134_000), agent), 'Cost unknown');
  assert.equal(spendLabel(spend(0, 0), agent), '');
});

test('a model nobody prices shows its estimate, marked, with a note (agent-computer-ux)', () => {
  const spend: AgentSpend = { runs: 1, tokens: 100_000, cost: 0.5, unpricedTokens: 100_000, estimatedCost: 1.5 };
  assert.equal(spentValue(spend), '≈ $2.00');
  assert.equal(spendLabel(spend, { ...agent, monthlyBudget: 3 }), '≈ $2.00 of $3');
  assert.match(spendNote(spend), /no known price/);
  assert.equal(spendNote({ ...spend, estimatedCost: 0 }), '');
});
