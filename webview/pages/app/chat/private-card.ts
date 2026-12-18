/**
 * The card when Privado refuses a turn (R5.8, UX audit U1-01): a cloud model picked by name, or no
 * model on this computer yet. Nothing was sent. With a local model it offers that model; without
 * one it offers to download the one recommended for this computer, with its size, shows the
 * download's progress in the card and sends the message again when it is done. "Turn off Private"
 * is always there. Which buttons show is decided in `route-reason.ts`, where it is tested.
 */
import { listen } from '../../../shared/tauri';
import { api } from '../core/api';
import { reported, shown } from '../core/call';
import type { HereModel, Profile } from '../core/generated/ipc';
import { profileReference } from '../core/profiles';
import { approvalNow, state } from '../core/state';
import { downloadSize } from '../core/this-computer';
import { downloadProfileModel } from '../settings/this-computer';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { PRIVATE_CHANGED } from './composer/private-badge';
import { NO_LOCAL, NO_LOCAL_BODY, NOT_HERE, PRIVATE_CHAT_BODY, privateActions, recommendedOffer } from './route-reason';

/** The card for `error`, one of the refusals `isPrivateRefusal` knows. */
export function privateCard(conversationId: string, error: string): HTMLElement {
  const text = h('div', {}, error === NOT_HERE ? NOT_HERE : error === NO_LOCAL ? NO_LOCAL_BODY : PRIVATE_CHAT_BODY);
  const actions = h('div', { class: 'error-actions' });
  const card = h('div', { class: 'error-card notice private-card' }, icon('shield', 16), h('div', { class: 'grow' }, h('strong', {}, 'Not sent'), text), actions);
  const again = (model: string) => void reported(api.send({ conversationId, text: '', model, speed: state.speed, approval: approvalNow(conversationId), resume: true })).catch(shown);
  const turnOffButton = () => h('button', { class: 'btn btn-secondary btn-sm', on: { click: () => void turnOff(() => again(state.model ?? profileReference('balanced'))) } }, 'Turn off Private');
  const draw = (hasLocal: boolean, offer: HereModel | null) => {
    if (!hasLocal && error !== NOT_HERE) text.textContent = NO_LOCAL_BODY;
    clear(
      actions,
      privateActions(hasLocal, offer).map((action) => {
        switch (action) {
          case 'useLocal':
            return h('button', { class: 'btn btn-primary btn-sm', on: { click: () => useProfile('balanced', again) } }, icon('shield', 14), 'Use the local model');
          case 'download':
            return h(
              'button',
              {
                class: 'btn btn-primary btn-sm',
                on: {
                  click: () =>
                    void download(
                      offer!,
                      actions,
                      () => useProfile(offer!.profile, again),
                      () => draw(false, offer)
                    ),
                },
              },
              icon('download', 14),
              `Download ${offer!.name ?? ''} (${downloadSize(offer!.sizeMb)})`
            );
          case 'turnOff':
            return turnOffButton();
        }
      })
    );
  };
  // What is here decides the buttons; until it is known, only "Turn off Private".
  clear(actions, turnOffButton());
  void api.modelProfiles().then(
    (view) => draw(Boolean(view.local.find((c) => c.profile === 'balanced')?.reference), recommendedOffer(view.here)),
    () => undefined
  );
  return card;
}

/** Picks `profile`, which Privado keeps on this computer, and sends the message again. */
function useProfile(profile: Profile, again: (model: string) => void) {
  state.model = profileReference(profile);
  state.speed = 'fast';
  void api.setDefaultModel(state.model);
  again(state.model);
}

async function turnOff(then: () => void) {
  const view = await reported(api.modelProfiles());
  await reported(api.setModelProfiles({ ...view.settings, private: false }));
  window.dispatchEvent(new Event(PRIVATE_CHANGED));
  then();
}

/**
 * Downloads `offer` with its progress in the card (`local-model-progress`), then `done`; `undo`
 * puts the buttons back when the person declines (above 5 GB it asks first) or it fails.
 */
async function download(offer: HereModel, actions: HTMLElement, done: () => void, undo: () => void) {
  const name = offer.name ?? '';
  const progress = h('span', { class: 'muted small private-progress', role: 'status' }, `Downloading ${name}… 0%`);
  clear(actions, progress);
  const stop = await listen<{ profile?: Profile; done: number; total: number }>('local-model-progress', (e) => {
    if (e.profile !== offer.profile || !e.total) return;
    progress.textContent = `Downloading ${name}… ${Math.floor((e.done / e.total) * 100)}%`;
  }).catch(() => () => undefined);
  try {
    if (await downloadProfileModel(offer.profile, name, offer.sizeMb)) {
      clear(actions, h('span', { class: 'muted small' }, 'Sending again…'));
      done();
    } else undo();
  } catch {
    undo();
  } finally {
    stop();
  }
}
