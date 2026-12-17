/**
 * Why Automático chose a reply's model (R5.8), as the reply shows it: the profile and a short
 * reason, "Rápido — pergunta simples". In simple mode it waits behind a small info button so the
 * reply stays quiet; in advanced mode it is a small pill. The person can say which profile should
 * have answered, which teaches the Decisor (`chat_correct_route`). No window code here, so it is
 * unit-tested; `route-pill.ts` draws it.
 */
import type { Profile, RouteNote, RouteReason } from '../core/generated/ipc';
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
  // R5.10: a chat whose history holds a confidential artifact (`artifact_gate::STOPPED`).
  'Not sent: this chat holds a confidential artifact, which stays on this computer, but there is no model here to answer it. Set one up under Settings → Model.',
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
 * The notes before a reply that say how it got here (`TurnRequest::route_notes`): who sent it,
 * which agent took the chat. Each is its own notice, never joined, so each is translated by its
 * pattern.
 */
export const ROUTE_NOTICES = ['Sent from {0}', 'Cortex handed this chat to {0}.'];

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
