/**
 * The model profiles as the window shows them: Rápido, Equilibrado and Inteligente (in English
 * here; the translations give the canonical names) and what each promises. A profile is a model
 * reference, `profile/<id>`, that the backend turns into a real model for every turn
 * (`src-tauri/src/chat/models/profiles.rs`); the window only names it and shows what it uses.
 */
import type { Profile, ProfileChoice, ProfilesView } from './generated/ipc';

export const PROFILES: readonly Profile[] = ['fast', 'balanced', 'smart'];

const PREFIX = 'profile/';

export const PROFILE_LABEL: Record<Profile, string> = { fast: 'Fast', balanced: 'Balanced', smart: 'Smart' };

/**
 * The choice that picks a profile for each message (Automático, `router.rs`). It is named for what
 * it does: "Automatic" is the approval mode, which stands beside it in the composer.
 */
export const AUTO_LABEL = 'Adaptive';

/** One line each, from report 04 §4.2. */
export const PROFILE_PROMISE: Record<Profile, string> = {
  fast: 'Simple questions, short answers, translations.',
  balanced: 'The best for every day: writing, summing up, explaining.',
  smart: 'Hard problems, code, analysis. Slower and costlier.',
};

/** The profile a model reference names, or null for any other model. */
export function profileOf(reference: string | null | undefined): Profile | null {
  if (!reference?.startsWith(PREFIX)) return null;
  const id = reference.slice(PREFIX.length);
  return (PROFILES as readonly string[]).includes(id) ? (id as Profile) : null;
}

export function profileReference(profile: Profile): string {
  return `${PREFIX}${profile}`;
}

/** What `profile` uses now: on this computer when Privado is on, else in the cloud. */
export function choiceFor(view: ProfilesView, profile: Profile): ProfileChoice | undefined {
  return (view.settings.private ? view.local : view.cloud).find((c) => c.profile === profile);
}

/** The one choice behind all three profiles, or null when they differ: offering it three times says nothing. */
export function oneModel(view: ProfilesView): ProfileChoice | null {
  const choices = PROFILES.map((p) => choiceFor(view, p));
  const first = choices[0];
  return first?.reference && choices.every((c) => c?.reference === first.reference) ? first : null;
}
