/**
 * Why Automático chose a reply's model (R5.8), as the reply shows it: the profile and a short
 * reason, "Rápido — pergunta simples". In simple mode it waits behind a small info button so the
 * reply stays quiet; in advanced mode it is a small pill. The person can say which profile should
 * have answered, which teaches the Decisor (`chat_correct_route`). No window code here, so it is
 * unit-tested; `route-pill.ts` draws it.
 */
import type { HereModel, Profile, RouteNote, RouteReason } from '../core/generated/ipc';
import { PROFILE_LABEL, PROFILES } from '../core/profiles';

/** The short reason after the profile's name; the backend's `RouteReason`. */
export const REASON: Record<RouteReason, string> = {
  simple: 'simple question',
  everyday: 'everyday request',
  hard: 'hard question',
  code: 'code in the message',
  attachment: 'attached content',
  image: 'an image to look at',
  long: 'long message',
  questions: 'several questions at once',
  analysis: 'asks for analysis',
  escalated: 'needed a stronger model',
  sensitive: 'personal data stays on this computer',
  private: 'Private keeps it on this computer',
  confidential: 'A confidential artifact stays on this computer',
};

/**
 * What the backend says when a message has to stay on this computer and there is no model here
 * (`decisor/routing.rs`). Listed so the error card is translated.
 */
export const STAY_HERE_ERRORS = [
  'Not sent: this message has personal data and Private keeps it on this computer, but there is no model here to answer it. Set one up under Settings → Model, or remove the personal data.',
  'Not sent: this message has personal data, so it stays on this computer, but there is no model here to answer it. Set one up under Settings → Model, or remove the personal data.',
  // R5.10: a chat or a message that holds or refers to confidential content (`artifact_gate::STOPPED`).
  'Not sent: this chat or message refers to something confidential, or to something that cannot be read, so it stays on this computer, but there is no model here to answer it. Set one up under Settings → Model, or start a new chat without it.',
  // It became confidential after the message was written (`egress::send::CONTENT_STAYS`).
  'Not sent: what this would send is confidential now, and stays on this computer.',
];

/**
 * What the backend says when, with Privado on, the person sends a message to a model picked by
 * name that is not on this computer (`connect::PRIVATE_CHAT`). The error card offers the local
 * model or turning Privado off; there is no way to send it anyway.
 */
export const PRIVATE_CHAT = 'Not sent: Private is on and this model is not on this computer. Use the local model, or turn off Private.';

/** The card's text under its "Not sent" title: the same sentence without repeating the title. */
export const PRIVATE_CHAT_BODY = 'Private is on and this model is not on this computer. Use the local model, or turn off Private.';

/**
 * What the backend says when no model can answer (`profiles::NO_LOCAL`, `profiles::NO_CLOUD`,
 * `local_models::NOT_HERE`), on any path: a turn, an errand's toast. Listed so the sentences are
 * translated (UX audit U1-01); the first two also get the Privado card (`private-card.ts`).
 */
export const NO_LOCAL = 'There is no model on this computer for this profile yet. Download the one Settings → Model offers for this computer, or turn off Private.';
export const NOT_HERE = 'This profile is not available on this computer: it needs more memory. With Private off, it uses the cloud.';
export const NO_CLOUD = 'Set up a service under Settings → Model first.';

/** The card's text when Privado is on and nothing here can answer yet. */
export const NO_LOCAL_BODY = 'Private is on, and there is no model on this computer yet. Download one to keep this chat here, or turn off Private.';

/** Whether `error` is Privado refusing a turn: a cloud model picked by name, or no model here. */
export function isPrivateRefusal(error: string): boolean {
  return error === PRIVATE_CHAT || error === NO_LOCAL || error === NOT_HERE;
}

/**
 * The model the card offers to download: Equilibrado's, the profile the app recommends, when it
 * fits this computer; else the smallest one that fits. Null when none fits.
 */
export function recommendedOffer(here: readonly HereModel[]): HereModel | null {
  const fits = here.filter((m) => m.id && !m.installed && m.fits);
  return fits.find((m) => m.profile === 'balanced') ?? [...fits].sort((a, b) => a.sizeMb - b.sizeMb)[0] ?? null;
}

/** The Privado card's buttons, in order. */
export type PrivateAction = 'useLocal' | 'download' | 'turnOff';

/**
 * What the card offers: "Use the local model" only when there is one here (it led nowhere
 * without, UX audit U1-01); else the download of `offer`; and always "Turn off Private".
 */
export function privateActions(hasLocal: boolean, offer: HereModel | null): PrivateAction[] {
  if (hasLocal) return ['useLocal', 'turnOff'];
  return offer ? ['download', 'turnOff'] : ['turnOff'];
}

/** A model as the window lists it: enough to name who serves it. */
interface Served {
  reference: string;
  vendor: string;
  providerLabel: string;
}

/**
 * Who a message goes to once Privado is off (audit C10), by name, so a button can say "Send to
 * Anthropic": the service of the model picked by name, else of the profiles' provider. Null
 * when it is not known; the button then says only "Send".
 */
export function destination(model: string | null, profilesProvider: string | null, models: readonly Served[]): string | null {
  const picked = model ? models.find((m) => m.reference === model) : undefined;
  if (picked && !picked.reference.startsWith('profile/') && picked.reference !== 'auto/router') return picked.providerLabel || picked.vendor;
  if (!profilesProvider) return null;
  return models.find((m) => m.vendor === profilesProvider)?.providerLabel || profilesProvider;
}

/**
 * What the backend says when an image read outside a turn (a library's OCR, a recording turned
 * into a skill) has to stay on this computer and no model here reads images
 * (`models/image_reader.rs`). Listed so the error is translated.
 */
export const IMAGE_STAYS_ERRORS = [
  'Not read: Private keeps images on this computer, and there is no model here that reads images. Download the Balanced model under Settings → Model, or turn off Private.',
  'Not read: this image is confidential and stays on this computer, and there is no model here that reads images. Download the Balanced model under Settings → Model.',
  // An errand the person asked for (a draft, a rewrite, a preview) with Privado on and no model
  // here (`connect::PRIVATE_ERRAND`); background errands skip quietly instead.
  'Not sent: Private keeps this on this computer, and there is no model here to do it. Download one under Settings → Model, or turn off Private.',
];

/**
 * The notice before a reply when a cloud model answered without the confidential artifacts the
 * turn would have read (R5.10, `artifact_gate::left_out`): one sentence for one artifact, one for
 * several (`{0}` is the quoted titles, joined). Listed so the notice is translated by its pattern.
 */
export const LEFT_OUT_NOTICES = ['Left out: “{0}” is confidential and stays on this computer, and there is no model here to read it.', 'Left out: {0} are confidential and stay on this computer, and there is no model here to read them.'];

/**
 * The same notice when a project's notebook or decisions cannot be read, so nothing says what is
 * confidential in its folder (`grounding/kept_notes.rs`); `{0}` is where a good copy goes.
 */
export const UNREAD_NOTICES = [
  'No note of this folder was read: a notebook or the decisions that belong to it cannot be read, so Cortex cannot tell what is confidential. Put a good copy back in Cortex’s data folder, at {0}, or sync with a device that has one.',
  'No note was read: a project’s decisions cannot be read, and the file does not say which project’s, so Cortex cannot tell what is confidential in any folder. Put a good copy back in Cortex’s data folder, at {0}, or sync with a device that has one.',
];

/**
 * The notes before a reply that say how it got here (`TurnRequest::route_notes`): who sent it,
 * which agent took the chat. Each is its own notice, never joined, so each is translated by its
 * pattern.
 */
export const ROUTE_NOTICES = ['Sent from {0}', 'Cortex handed this chat to {0}.'];

/** The engine's line about an answer it corrected (`proof.rs`), translated by its pattern. */
export const CORRECTED_NOTICE = 'Cortex checked this answer before the end and corrected: {0}';

function profileOf(id: string): Profile | null {
  return (PROFILES as readonly string[]).includes(id) ? (id as Profile) : null;
}

/** What the reply shows of its route. */
export interface RouteView {
  /** `info`: a small button (simple mode); `pill`: the reason in the row (advanced). */
  kind: 'info' | 'pill';
  /** The profile that answered, by its English name (translated on the page). */
  label: string;
  reason: string;
  /** The profile the person said should have answered, if they did. */
  corrected: Profile | null;
  /** The profiles offered under "Should have used", each marked when it is the chosen one. */
  options: { profile: Profile; label: string; chosen: boolean }[];
}

/** The view of `route`, or null when Automático did not choose this reply's model. */
export function routeView(route: RouteNote | null | undefined, advanced: boolean): RouteView | null {
  const profile = route ? profileOf(route.profile) : null;
  if (!route || !profile) return null;
  const corrected = route.corrected ? profileOf(route.corrected) : null;
  const chosen = corrected ?? profile;
  return {
    kind: advanced ? 'pill' : 'info',
    label: PROFILE_LABEL[profile],
    reason: REASON[route.reason],
    corrected,
    options: PROFILES.map((p) => ({ profile: p, label: PROFILE_LABEL[p], chosen: p === chosen })),
  };
}
