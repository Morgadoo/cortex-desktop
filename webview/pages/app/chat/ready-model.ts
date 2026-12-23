/** The model a saved chat goes on with when its button is pressed before the list of models arrived. */
import { MODELS_LOADING, reloadModels } from '../core/models';
import { state } from '../core/state';
import { toast } from '../ui/overlay';
import { composerModel } from './composer/answering';

/**
 * The composer's model, or this chat's own after waiting for the list. Right after Cortex opens the
 * chat is already there and the list is not: the press counts, it does not ask for a model the chat
 * already has. `null` when there is none, and the person was told why.
 */
export async function readyModel(conversationId: string): Promise<string | null> {
  if (state.model) return state.model;
  if (!state.modelsLoaded) await reloadModels().catch(() => undefined);
  const model = composerModel(conversationId, state.conversations, state.models, state.defaultModel, state.model);
  if (!model) toast(state.modelsLoaded ? 'Choose a model first.' : MODELS_LOADING, 'error');
  // Someone who opened another chat meanwhile keeps what that one shows.
  else if (state.view.kind === 'chat' && state.view.id === conversationId) state.model = model;
  return model;
}
