/** U2-03: the composer names the model that really answers. */
import assert from 'node:assert/strict';
import test from 'node:test';
import type { Agent, ConversationSummary } from '../../core/api';
import { agentModel, answeringModel, chatModel, composerModel, keepChatModel } from './answering';

const agents = [{ id: 'brief', name: 'Resumo da manhã', model: 'openai/claude-haiku-5-5' } as Agent, { id: 'free', name: 'Livre', model: null } as Agent];
const chats = [{ id: 'run-1', agentId: 'brief' } as ConversationSummary, { id: 'plain', agentId: null } as ConversationSummary, { id: 'free-1', agentId: 'free' } as ConversationSummary];
const CLI = 'agentcli/claude-code';

test('a project turn keeps the submitted model when the role changes', () => {
  const run = { id: 'run', agentId: 'brief', runStart: { model: 'local/first', attribution: { projectId: 'p' } } } as ConversationSummary;
  assert.equal(answeringModel({ conversationId: 'run' }, CLI, [run], agents), 'local/first');
});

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

test('every chat keeps its own model; a new chat starts with the default', () => {
  const models = [{ reference: 'openai/claude-opus-5-5' }, { reference: 'openai/local/mistral-5-nano' }, { reference: 'openai/claude-haiku-5-5' }];
  const list = [
    { id: 'task', codeTaskId: 't1', model: 'openai/claude-opus-5-5' } as ConversationSummary,
    { id: 'chat', codeTaskId: null, model: 'openai/local/mistral-5-nano' } as ConversationSummary,
    { id: 'gone', codeTaskId: 't2', model: 'removed/model' } as ConversationSummary,
    { id: 'fresh', codeTaskId: 't3', model: null } as ConversationSummary,
  ];
  // The dogfood: nano used in one task must not answer the Opus task.
  assert.equal(chatModel('task', list, models), 'openai/claude-opus-5-5');
  assert.equal(chatModel('chat', list, models), 'openai/local/mistral-5-nano');
  assert.equal(chatModel('gone', list, models), null, 'a model no longer offered is not forced');
  assert.equal(chatModel(null, list, models), null);
  // The parallel demo: a task that never ran starts with the default, not the last task's pick.
  const def = 'openai/claude-haiku-5-5';
  assert.equal(composerModel('fresh', list, models, def, 'openai/local/mistral-5-nano'), def);
  assert.equal(composerModel(null, list, models, def, 'openai/local/mistral-5-nano'), def);
  assert.equal(composerModel('task', list, models, def, 'openai/local/mistral-5-nano'), 'openai/claude-opus-5-5');
  assert.equal(composerModel(null, list, models, null, 'x/y'), 'x/y', 'before the models load');
  // Choosing another model in a chat is how it changes, for that chat only.
  assert.equal(keepChatModel('task', list, 'openai/claude-haiku-5-5'), true);
  assert.equal(chatModel('task', list, models), 'openai/claude-haiku-5-5');
  assert.equal(list[1]!.model, 'openai/local/mistral-5-nano', 'another chat is left as it is');
  assert.equal(keepChatModel('unknown', list, 'openai/claude-opus-5-5'), false);
});

test('a chat answered through a profile opens on the profile, not on the model it became', () => {
  const models = [{ reference: 'profile/balanced' }, { reference: 'openai/claude-sonnet-5-5' }, { reference: 'openai/claude-haiku-5-5' }];
  const list = [{ id: 'chat', model: 'openai/claude-sonnet-5-5', chosenModel: 'profile/balanced' } as ConversationSummary];
  assert.equal(chatModel('chat', list, models), 'profile/balanced');
  assert.equal(chatModel('chat', list, models.slice(1)), 'openai/claude-sonnet-5-5', 'a choice no longer offered');
  // A model picked by name takes its place.
  keepChatModel('chat', list, 'openai/claude-haiku-5-5');
  assert.equal(chatModel('chat', list, models), 'openai/claude-haiku-5-5');
});
