/**
 * Which model answers in the composer's chat (U2-03): an agent with a model of its own answers
 * with that model, in a new chat with it and in every chat it already has (its scheduled runs
 * included), whatever the composer had chosen; anywhere else, the composer's model. The composer
 * shows this one, and a message sends it, so what the button says is what answers.
 *
 * A code task keeps its model (change `dogfood-fixes-1`): opening its chat brings back the model
 * it last ran with, so a model used in another chat never answers the task silently. Choosing
 * another model in the task's chat is how it changes.
 */
import type { Agent, ConversationSummary } from '../../core/api';

/** Where the composer is: the open chat, or a new chat with an agent. */
export interface ComposerPlace {
  conversationId: string | null;
  /** A new chat's agent, from the home view. */
  agentId?: string | null;
}

/** The agent whose own model answers here, with that model; `null` when the composer's does. */
export function agentModel(place: ComposerPlace, conversations: readonly ConversationSummary[], agents: readonly Agent[]): { agent: Agent; model: string } | null {
  const id = place.conversationId ? conversations.find((c) => c.id === place.conversationId)?.agentId : place.agentId;
  const agent = id ? agents.find((a) => a.id === id) : undefined;
  return agent?.model ? { agent, model: agent.model } : null;
}

/** The model a message from here is sent with. */
export function answeringModel(place: ComposerPlace, chosen: string | null, conversations: readonly ConversationSummary[], agents: readonly Agent[]): string | null {
  return agentModel(place, conversations, agents)?.model ?? chosen;
}

/** The model a code task's chat last ran with, when it is still offered; `null` for any other chat. */
export function taskModel(conversationId: string | null, conversations: readonly ConversationSummary[], available: readonly { reference: string }[]): string | null {
  const chat = conversationId ? conversations.find((c) => c.id === conversationId) : undefined;
  const model = chat?.codeTaskId ? chat.model : null;
  return model && available.some((m) => m.reference === model) ? model : null;
}

/** Records a model chosen in a code task's chat as the task's, so reopening the chat keeps it; true when it did. */
export function keepTaskModel(conversationId: string | null, conversations: ConversationSummary[], model: string | null): boolean {
  const chat = conversationId ? conversations.find((c) => c.id === conversationId) : undefined;
  if (!chat?.codeTaskId || !model) return false;
  chat.model = model;
  return true;
}
