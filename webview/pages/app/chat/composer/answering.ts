/**
 * Which model answers in the composer's chat (U2-03): an agent with a model of its own answers
 * with that model, in a new chat with it and in every chat it already has (its scheduled runs
 * included), whatever the composer had chosen; anywhere else, the composer's model. The composer
 * shows this one, and a message sends it, so what the button says is what answers.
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
