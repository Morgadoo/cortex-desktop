/**
 * Which model answers in the composer's chat (U2-03): an agent with a model of its own answers
 * with that model, in a new chat with it and in every chat it already has (its scheduled runs
 * included), whatever the composer had chosen; anywhere else, the composer's model. The composer
 * shows this one, and a message sends it, so what the button says is what answers.
 *
 * Each chat keeps its model (changes `dogfood-fixes-1` for code tasks, `parallel-work-clarity`
 * for every chat): opening a chat brings back the model it last ran with or was given, so a model
 * picked in another task never answers this one silently. Choosing another model in a chat changes
 * that chat only; choosing one in a new chat sets the default that new chats start with.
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
  const chat = place.conversationId ? conversations.find((c) => c.id === place.conversationId) : undefined;
  const id = place.conversationId ? chat?.agentId : place.agentId;
  const agent = id ? agents.find((a) => a.id === id) : undefined;
  if (agent && chat?.runStart?.attribution) return { agent, model: chat.runStart.model };
  return agent?.model ? { agent, model: agent.model } : null;
}

/** The model a message from here is sent with. */
export function answeringModel(place: ComposerPlace, chosen: string | null, conversations: readonly ConversationSummary[], agents: readonly Agent[]): string | null {
  return agentModel(place, conversations, agents)?.model ?? chosen;
}

/** The profile or model a chat was given or last ran with, when it is still offered; `null` for a new chat or one with none. */
export function chatModel(conversationId: string | null, conversations: readonly ConversationSummary[], available: readonly { reference: string }[]): string | null {
  const chat = conversationId ? conversations.find((c) => c.id === conversationId) : undefined;
  // The choice, where another model answered for it: a profile, not the model it turned into.
  const offered = (model: string | null | undefined) => available.some((m) => m.reference === model);
  return [chat?.chosenModel, chat?.model].find(offered) ?? null;
}

/**
 * The model the composer shows in `conversationId`: the chat's own, else the default model (a
 * new chat, or a task that never ran), else what it showed before the models loaded.
 */
export function composerModel(conversationId: string | null, conversations: readonly ConversationSummary[], available: readonly { reference: string }[], defaultModel: string | null, current: string | null): string | null {
  return chatModel(conversationId, conversations, available) ?? defaultModel ?? current;
}

/** Records `model` as the chat's own, so reopening it keeps it; true when the chat is known. */
export function keepChatModel(conversationId: string | null, conversations: ConversationSummary[], model: string | null): boolean {
  const chat = conversationId ? conversations.find((c) => c.id === conversationId) : undefined;
  if (!chat || !model) return false;
  chat.model = model;
  chat.chosenModel = undefined;
  return true;
}
