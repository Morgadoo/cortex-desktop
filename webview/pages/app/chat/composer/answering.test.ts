/** U2-03: the composer names the model that really answers. */
import assert from 'node:assert/strict';
import test from 'node:test';
import type { Agent, ConversationSummary } from '../../core/api';
import { agentModel, answeringModel } from './answering';

const agents = [{ id: 'brief', name: 'Resumo da manhã', model: 'openai/claude-haiku-5-5' } as Agent, { id: 'free', name: 'Livre', model: null } as Agent];
const chats = [{ id: 'run-1', agentId: 'brief' } as ConversationSummary, { id: 'plain', agentId: null } as ConversationSummary, { id: 'free-1', agentId: 'free' } as ConversationSummary];
const CLI = 'agentcli/claude-code';

test("an agent's chat answers with the agent's model, whatever the composer chose", () => {
  // The audit: the composer said "Claude Code" while Claude Haiku answered the agent's run.
  assert.equal(answeringModel({ conversationId: 'run-1' }, CLI, chats, agents), 'openai/claude-haiku-5-5');
  assert.equal(agentModel({ conversationId: 'run-1' }, chats, agents)?.agent.name, 'Resumo da manhã');
  // A new chat with the agent, from its home view.
  assert.equal(answeringModel({ conversationId: null, agentId: 'brief' }, CLI, chats, agents), 'openai/claude-haiku-5-5');
});

test("elsewhere, and under an agent without a model of its own, the composer's model answers", () => {
  assert.equal(answeringModel({ conversationId: 'plain' }, CLI, chats, agents), CLI);
  assert.equal(answeringModel({ conversationId: 'free-1' }, CLI, chats, agents), CLI);
  assert.equal(answeringModel({ conversationId: null }, null, chats, agents), null);
  assert.equal(agentModel({ conversationId: 'free-1' }, chats, agents), null);
});
