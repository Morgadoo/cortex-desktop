/** When a turn ends: the next queued message goes, or follow-ups are suggested under the answer. */
import { api, type Conversation } from '../core/api';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { followUpsOn, state } from '../core/state';
import { earlierChats, finishQueue, followUps, pausedQueues, queued, settleEarlier, settleQueue } from './queue';
import { send, temporaryChats } from './send';
import { sendQueued } from './steer';
import { composer } from './composer/current';
import { viewCache } from './views';
import { announce } from '../ui/a11y';
import { translate } from '../core/i18n';

/** After a turn ends: the next queued message goes, or else follow-ups are suggested. */
export function turnEnded(id: string, ok: boolean, saved: Conversation | undefined) {
  // A screen reader hears that the answer on screen is complete, once (its words were not read as they came).
  if (ok && state.view.kind === 'chat' && state.view.id === id) announce(translate('Answer ready') ?? 'Answer ready');
  finishQueue(id, ok, saved, {
    renderChips: () => composer.renderChips(),
    send: (text) => void sendQueued(id, text).then((sent) => sent || composer.renderChips()),
    suggest: suggestFollowUps,
  });
}

/**
 * A turn of `id` ended: what the person wrote meanwhile, and the task does not have, goes to its
 * queue at once. A chat that is not on screen has nobody to reload it, so its next message goes
 * from here.
 */
export function settleWaiting(id: string, clean: boolean, onScreen: boolean) {
  if (settleQueue(id, clean)) void checkEarlier(id);
  if (composer.conversationId === id) composer.renderChips();
  if (!onScreen && clean && queued.has(id) && !pausedQueues.has(id)) {
    void api
      .conversation(id)
      .catch(() => undefined)
      .then((saved) => turnEnded(id, true, saved));
  }
}

/** Sorts out what `id` had waiting before this window opened, with the saved conversation. */
async function checkEarlier(id: string) {
  try {
    settleEarlier(await api.conversation(id));
    if (composer.conversationId === id) composer.renderChips();
  } catch {
    // The chat cannot be read now: what it had waiting stays on this device.
  }
}

/** Once, as the window opens: what waited when Cortex closed is there to send, edit or remove. */
export function restoreWaiting() {
  for (const id of earlierChats()) void checkEarlier(id);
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
        h('span', { dir: 'auto' }, text)
      )
    )
  );
}
