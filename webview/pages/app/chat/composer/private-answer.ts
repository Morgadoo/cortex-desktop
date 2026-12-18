/**
 * Who answers while Privado is on (audit C9): the composer said "Privado" beside "Claude Haiku
 * 5.5", and nobody could tell who would answer. With Privado on, the composer names the model on
 * this computer that answers, or says plainly that there is none yet and offers its download.
 * A model picked by name that runs elsewhere gives way to the local one when the message is
 * sent from the composer, so what the button says is what answers. No window code here, so it
 * is unit-tested; `private-model.ts` draws it.
 */
import type { HereModel, Profile, ProfilesView } from '../../core/generated/ipc';
import { profileOf } from '../../core/profiles';
import { recommendedOffer } from '../route-reason';

/** The vendor of the models the app runs itself (`local_models::VENDOR`). */
const LOCAL_VENDOR = 'local/';

/** The profiles a model picked by name gives way to, nearest to Equilibrado first, as errands do. */
const NEAREST: readonly Profile[] = ['balanced', 'fast', 'smart'];

/** Automático's reference (`router::AUTO`): the backend routes it, here when Privado is on. */
const AUTO = 'auto/router';

/** Who answers with Privado on: a model here, or none yet with the download to offer. */
export type PrivateAnswer = { kind: 'here'; reference: string; name: string } | { kind: 'none'; offer: HereModel | null };

/** Whether `reference` names a model on this computer. */
export function runsHere(view: ProfilesView, reference: string): boolean {
  return reference.startsWith(LOCAL_VENDOR) || view.localModels.some((m) => m.reference === reference);
}

/**
 * Who answers a message sent with `chosen` while Privado is on. A profile answers with its own
 * model here, or with none (the backend then refuses it and the card offers the download); a
 * model here answers itself; anything else (a cloud model, Automático) gives way to the local
 * model nearest to Equilibrado.
 */
export function privateAnswer(view: ProfilesView, chosen: string | null): PrivateAnswer {
  const local = (p: Profile) => view.local.find((c) => c.profile === p && c.reference);
  const none: PrivateAnswer = { kind: 'none', offer: recommendedOffer(view.here) };
  const profile = profileOf(chosen);
  if (profile) {
    const c = local(profile);
    return c?.reference ? { kind: 'here', reference: c.reference, name: c.name ?? c.reference.split('/').pop()! } : none;
  }
  if (chosen && runsHere(view, chosen)) {
    const m = view.localModels.find((x) => x.reference === chosen);
    return { kind: 'here', reference: chosen, name: m?.name ?? chosen.split('/').pop()! };
  }
  for (const p of NEAREST) {
    const c = local(p);
    if (c?.reference) return { kind: 'here', reference: c.reference, name: c.name ?? c.reference.split('/').pop()! };
  }
  return none;
}

/**
 * The model a composer message goes with while Privado is on: `model` itself, unless it runs
 * elsewhere and is not a profile or Automático (those the backend keeps here by itself); then
 * the local model that answers instead. With no model here it stays, and the backend refuses
 * it with the card that offers the download.
 */
export function privateSendModel(view: ProfilesView | null, privateOn: boolean, model: string): string {
  if (!privateOn || !view || profileOf(model) || model === AUTO || runsHere(view, model)) return model;
  const answer = privateAnswer(view, model);
  return answer.kind === 'here' ? answer.reference : model;
}
