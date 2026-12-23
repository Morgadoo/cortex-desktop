/** The failed card's "Use another model": the picker, then the same reply goes on with the choice. */
import { api, type Model } from '../core/api';
import type { ProfilesView } from '../core/generated/ipc';
import { callQuiet, reported, shown } from '../core/call';
import { keepChatModel } from './composer/answering';
import { openModelPicker } from './composer/pickers';
import { openSettings } from '../settings/index';
import { approvalNow, changed, state } from '../core/state';
import { h } from '../ui/h';
import { button } from '../ui/ui';
import { recoveryModels, type Recovery } from './recovery-models';

export function anotherModelButton(conversationId: string, failedModels: readonly string[]): HTMLElement {
  const label = h('span', {}, 'Use another model');
  const control = button({ variant: 'primary', icon: 'apps' });
  control.append(label);
  const find = async (): Promise<Recovery> => {
    // Quiet: this only labels a button, and the card already says what went wrong.
    const view = (await callQuiet<ProfilesView>('chat_model_profiles')) ?? null;
    const chat = state.conversations.find((c) => c.id === conversationId);
    const failed = failedModels.length ? failedModels : chat?.model ? [chat.model] : [];
    // A chat opened as Cortex starts is drawn before the list of models arrives.
    const listed = state.models.length ? { models: state.models, defaultModel: state.defaultModel } : await callQuiet<{ models: Model[]; defaultModel: string | null }>('chat_list_models');
    return recoveryModels({ models: listed?.models ?? [], view, confidential: chat?.confidential ?? false, failed, defaultModel: listed?.defaultModel ?? null });
  };
  const none = (r: Recovery) => !r.yours.length && !r.more.length;
  // With nothing else to offer, the button leads to where a model is added.
  void find().then(
    (r) => {
      if (none(r)) label.textContent = 'Add another model';
    },
    () => undefined
  );
  const choose = (model: string) => {
    // The chat's own model from now on; the default for new chats stays.
    state.model = model;
    keepChatModel(conversationId, state.conversations, model);
    changed();
    void reported(api.send({ conversationId, text: '', model, speed: state.speed, approval: approvalNow(conversationId), resume: true })).catch(shown);
  };
  control.addEventListener('click', async () => {
    const recovery = await find();
    if (none(recovery)) return void openSettings('model', 'providers-and-api-keys');
    void reported(openModelPicker(control, () => undefined, { ...recovery, choose }));
  });
  return control;
}
