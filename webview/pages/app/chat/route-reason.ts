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
};

/**
 * What the backend says when a message has to stay on this computer and there is no model here
 * (`decisor/routing.rs`). Listed so the error card is translated.
 */
export const STAY_HERE_ERRORS = [
  'Not sent: this message has personal data and Private keeps it on this computer, but there is no model here to answer it. Set one up under Settings → Model, or remove the personal data.',
  'Not sent: this message has personal data, so it stays on this computer, but there is no model here to answer it. Set one up under Settings → Model, or remove the personal data.',
];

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
