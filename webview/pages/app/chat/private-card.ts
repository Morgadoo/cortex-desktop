/**
 * The card when Privado refuses a turn (R5.8, UX audit U1-01): a cloud model picked by name, or no
 * model on this computer yet. Nothing was sent. With a local model it offers that model; without
 * one it offers to download the one recommended for this computer, with its size, shows the
 * download's progress in the card and sends the message again when it is done. "Turn off Private"
 * is always there, and it only turns Privado off (audit C10): the card then says the message has
 * not left this computer and offers "Send to" the service it would go to, so sending out is the
 * person's own press. The advanced setting `privateOffSends` puts back the one click, as a
 * secondary "Turn off and send to …". Which buttons show is decided in `route-reason.ts`.
 */
import { listen } from '../../../shared/tauri';
import { api } from '../core/api';
import { reported, shown } from '../core/call';
import type { HereModel, Profile } from '../core/generated/ipc';
import { profileReference } from '../core/profiles';
import { approvalNow, state } from '../core/state';
import { privateOffSends } from '../core/prefs';
import { downloadSize } from '../core/this-computer';
import { downloadProfileModel } from '../settings/this-computer';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { PRIVATE_CHANGED } from './composer/private-badge';
import { destination, NO_LOCAL, NO_LOCAL_BODY, NOT_HERE, PRIVATE_CHAT_BODY, privateActions, recommendedOffer } from './route-reason';

/** The card for `error`, one of the refusals `isPrivateRefusal` knows. */
export function privateCard(conversationId: string, error: string): HTMLElement {
  // What to do about it is said once it is known whether there is a model here.
  const text = h('div', {}, error === NOT_HERE ? NOT_HERE : 'Private is on, and this message was not sent.');
  const actions = h('div', { class: 'error-actions' });
  const title = h('strong', {}, 'Not sent');
  const card = h('div', { class: 'error-card notice private-card' }, icon('shield', 16), h('div', { class: 'grow' }, title, text), actions);
  const again = (model: string) => void reported(api.send({ conversationId, text: '', model, speed: state.speed, approval: approvalNow(conversationId), resume: true })).catch(shown);
  const cloudModel = () => state.model ?? profileReference('balanced');
  // Where the message would go with Privado off, once the profiles are read.
  let to: string | null = null;
  let turnedOff = false;
  // Off: the card says so and the person sends; nothing leaves on this click (C10).
  const offNow = () =>
    void turnOff((provider) => {
      turnedOff = true;
      to = destination(cloudModel(), provider, state.models);
      title.textContent = 'Private is off';
      text.textContent = 'The message has not left this computer. Send it when you are ready.';
      const send = h('button', { class: 'btn btn-primary btn-sm', on: { click: () => again(cloudModel()) } }, icon('send', 14), to ? `Send to ${to}` : 'Send');
      clear(actions, send);
    });
  const turnOffButton = () => h('button', { class: 'btn btn-secondary btn-sm', on: { click: offNow } }, 'Turn off Private');
  // The advanced setting's one click: secondary, and it names the destination.
  const turnOffAndSend = () => (to && privateOffSends.get() ? h('button', { class: 'btn btn-secondary btn-sm', on: { click: () => void turnOff(() => again(cloudModel())) } }, `Turn off and send to ${to}`) : turnOffButton());
  const draw = (hasLocal: boolean, offer: HereModel | null) => {
    if (error !== NOT_HERE) text.textContent = hasLocal ? PRIVATE_CHAT_BODY : NO_LOCAL_BODY;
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
            return turnOffAndSend();
        }
      })
    );
  };
  // What is here decides the buttons; until it is known, only "Turn off Private".
  clear(actions, turnOffButton());
  void api.modelProfiles().then(
    (view) => {
      // The initial lookup can finish after the person has already turned Private off.
      if (turnedOff) return;
      to = destination(cloudModel(), view.provider, state.models);
      draw(Boolean(view.local.find((c) => c.profile === 'balanced')?.reference), recommendedOffer(view.here));
    },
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

async function turnOff(then: (provider: string | null) => void) {
  const view = await reported(api.modelProfiles());
  await reported(api.setModelProfiles({ ...view.settings, private: false }));
  window.dispatchEvent(new Event(PRIVATE_CHANGED));
  then(view.provider);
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
