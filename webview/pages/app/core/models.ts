/**
 * The model list in state: reloading it, keeping the chosen model one that exists, and picking a
 * model for the chat in the composer or as the default for new chats.
 */
import { api } from './api';
import { callQuiet } from './call';
import { nameOf } from './model-list';
import { changed, state } from './state';

/** Said when something needs the model list before it has arrived. */
export const MODELS_LOADING = 'Your models are still loading. Try again in a moment.';

/** The name of a model as a person reads it, wherever one is named. */
export function modelName(reference: string): string {
  return nameOf(reference, state.models);
}

/** Reloads models after providers change, keeping the chosen one when it still exists. */
export async function reloadModels() {
  const { models, defaultModel } = await api.models();
  state.models = models;
  state.modelsLoaded = true;
  state.defaultModel = defaultModel;
  if (!state.model || (!state.model.startsWith('mistral/') && !models.some((m) => m.reference === state.model))) state.model = defaultModel;
  changed();
}

/**
 * `reference` picked in the composer of `conversationId` (change `parallel-work-clarity`): in a
 * saved chat it becomes that chat's model only, so another task keeps its own; in a new chat it
 * becomes the default model new chats start with.
 */
export function pickModel(reference: string, conversationId: string | null) {
  state.model = reference;
  const chat = conversationId ? state.conversations.find((c) => c.id === conversationId) : undefined;
  if (chat) {
    chat.model = reference;
    chat.chosenModel = undefined;
    void callQuiet('chat_set_conversation', { update: { id: chat.id, model: reference } });
    return;
  }
  state.defaultModel = reference;
  void api.setDefaultModel(reference);
}
