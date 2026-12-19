/** When a turn ends: the next queued message goes, or follow-ups are suggested under the answer. */
import { api, type Conversation } from '../core/api';
import { voiceTurnEnded } from '../voice/voice';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { followUpsOn, state } from '../core/state';
import { finishQueue, followUps } from './queue';
import { send, temporaryChats } from './send';
import { composer } from './composer/current';
import { viewCache } from './views';
import { announce } from '../ui/a11y';
import { translate } from '../core/i18n';

/** After a turn ends: the next queued message goes, or else follow-ups are suggested. */
export function turnEnded(id: string, ok: boolean, saved: Conversation | undefined) {
  voiceTurnEnded(id, ok);
  // A screen reader hears that the answer on screen is complete, once (its words were not read as they came).
  if (ok && state.view.kind === 'chat' && state.view.id === id) announce(translate('Answer ready') ?? 'Answer ready');
  finishQueue(id, ok, saved, { renderChips: () => composer.renderChips(), send, suggest: suggestFollowUps });
}

async function suggestFollowUps(id: string) {
  const model = state.model;
  if (!followUpsOn() || !model || temporaryChats.has(id)) return;
  try {
    const list = await api.followUps(id, model);
    // Something was sent meanwhile: these no longer fit.
    if (state.live.has(id)) return;
    followUps.set(id, list);
    if (viewCache.chat?.key === `chat:${id}`) viewCache.chat.showAddedBelow();
  } catch {
    // Suggestions are optional; a failed request shows none.
  }
}

export function followUpRow(id: string): HTMLElement | null {
  const list = followUps.get(id);
  if (!list?.length) return null;
  return h(
    'div',
    { class: 'follow-ups' },
    h('span', { class: 'follow-ups-label' }, 'Follow-ups'),
    list.map((text) =>
      h(
        'button',
        {
          class: 'follow-up',
          on: {
            click: () => {
              followUps.delete(id);
              void send(text, id);
            },
          },
        },
        icon('forward', 14),
        h('span', {}, text)
      )
    )
  );
}
