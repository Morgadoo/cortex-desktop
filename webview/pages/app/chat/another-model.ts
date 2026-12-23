/** The failed card's "Use another model": the picker, then the same reply goes on with the choice. */
import { api } from '../core/api';
import { reported, shown } from '../core/call';
import { keepChatModel } from './composer/answering';
import { openModelPicker } from './composer/pickers';
import { privateView, readProfiles } from './composer/private-badge';
import { openSettings } from '../settings/index';
import { approvalNow, changed, state } from '../core/state';
import { h } from '../ui/h';
import { button } from '../ui/ui';
import { recoveryModels, type Recovery } from './recovery-models';

export function anotherModelButton(conversationId: string, failedModels: readonly string[], variant: 'primary' | 'secondary' = 'primary'): HTMLElement {
  /** What can answer instead, as the window knows it now. */
  const models = (): Recovery => {
    const chat = state.conversations.find((c) => c.id === conversationId);
    const failed = failedModels.length ? failedModels : chat?.model ? [chat.model] : [];
    return recoveryModels({ models: state.models, view: privateView(), confidential: chat?.confidential ?? false, failed, defaultModel: state.defaultModel });
  };
  // Known only once both the models and who answers on this computer are.
  const none = () => {
    if (!state.models.length || !privateView()) return false;
    const { yours, more } = models();
    return !yours.length && !more.length;
  };
  const label = h('span', {});
  const control = button({
    variant,
    icon: 'apps',
    onClick: () => {
      // With nothing else to offer, the button leads to where a model is added.
      if (none()) return void openSettings('model', 'providers-and-api-keys');
      openModelPicker(control, () => undefined, { models, choose });
    },
  });
  const name = () => {
    label.textContent = none() ? 'Add another model' : 'Use another model';
  };
  name();
  control.append(label);
  if (!privateView()) void readProfiles().then(name, () => undefined);
  const choose = (model: string) => {
    // The chat's own model from now on; the default for new chats stays.
    state.model = model;
    keepChatModel(conversationId, state.conversations, model);
    changed();
    void reported(api.send({ conversationId, text: '', model, speed: state.speed, approval: approvalNow(conversationId), resume: true })).catch(shown);
  };
  return control;
}
