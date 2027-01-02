/**
 * The first-run welcome's model, without the window: its four steps, when it shows, what it
 * stores, and the "connect a service" flow (check the key, then save it). The dialog that draws
 * it is pages/welcome.ts; keeping the rules here lets them be tested without a page.
 *
 * Its choices are this window's conveniences, like `showAdvanced` and the language, so they live
 * in local storage (core/prefs.ts): nothing in Rust reads them.
 */
import type { KeyCheck, ProviderView } from './generated/ipc';
import type { Judged } from './this-computer';
import { choice, flag } from './prefs';
import { PROVIDER_SAVE_MESSAGE, providerSaveFailure, type ProviderSaveFailure } from './provider-save';

export const STEPS = ['place', 'service', 'profile', 'ready'] as const;
export type Step = (typeof STEPS)[number];

/** Where the person works: it only changes the home screen's suggestions. */
export const PLACES = ['personal', 'work', 'study'] as const;
export type Place = (typeof PLACES)[number];

/** On once the welcome was finished or skipped: it never opens by itself again. */
export const welcomeDone = flag('cortex.welcome.done', false);

/** The step to reopen at after a reload the welcome caused (a new language); '' when none. */
export const welcomeResume = choice<Step | ''>('cortex.welcome.step', ['', ...STEPS], '');

/** Step 1's answer; '' until chosen. */
export const workPlace = choice<Place | ''>('cortex.welcome.place', ['', ...PLACES], '');

/** The step after `step`, or null after the last: the welcome is finished. */
export function nextStep(step: Step): Step | null {
  return STEPS[STEPS.indexOf(step) + 1] ?? null;
}

/** The step before `step`, or null on the first. */
export function previousStep(step: Step): Step | null {
  const i = STEPS.indexOf(step);
  return i > 0 ? STEPS[i - 1]! : null;
}

/**
 * Where the assistant's model runs, as the service step offers it (UX audit M2, U1-02): on this
 * computer first, since nothing leaves it; nothing is chosen for the person.
 */
export const WHERE = ['local', 'cloud'] as const;
export type Where = (typeof WHERE)[number];

/** The service step's choice when it opens: none, so no provider is picked for the person. */
export const INITIAL_WHERE: Where | '' = '';

export interface CatalogueChoice {
  kind: string;
  sizeMb: number;
  fit?: (Judged & { score: number; bestQuant: string | null }) | null;
}

/** Prefer a responsive chat model. Keep speech separate: it cannot answer a chat. */
export function recommendations<T extends CatalogueChoice>(models: T[], preferredSpeech?: T): T[] {
  const best = (kind: string) =>
    models.filter((m) => m.kind === kind && m.fit && m.fit.verdict !== 'notAvailable').sort((a, b) => Number(b.fit!.verdict === 'runs') - Number(a.fit!.verdict === 'runs') || b.fit!.score - a.fit!.score || a.sizeMb - b.sizeMb)[0];
  const speech = preferredSpeech?.kind === 'speech' && preferredSpeech.fit?.verdict === 'runs' ? preferredSpeech : best('speech');
  return [best('chat'), speech].filter((m): m is T => m !== undefined);
}

export function hasChatModel(models: { vendor: string }[]): boolean {
  return models.some((m) => m.vendor !== 'auto' && m.vendor !== 'profile');
}

/**
 * The one sentence a cloud choice shows: what is sent and to whom. `label` is the chosen
 * service's name, or null before one is chosen.
 */
export function cloudNotice(label: string | null): string {
  return label ? `What you write, and the files you share, are sent to ${label}.` : 'What you write, and the files you share, are sent to the service you choose.';
}

/** The same for a server that is a program on this computer, which may pass it on itself. */
export function localNotice(host: string): string {
  return `What you write, and the files you share, go to ${host}, a program on this computer.`;
}

/** A provider the user already set up: one that works, holds a key, or was switched on. */
export function setUp(provider: ProviderView): boolean {
  return provider.ready || provider.settings.hasKey || provider.settings.enabled;
}

/**
 * Whether the welcome opens at startup: never once done; otherwise when it was interrupted by
 * its own reload, or when nothing is set up (a fresh profile).
 */
export function shouldShowWelcome(s: { done: boolean; resumeAt: Step | null; providers: ProviderView[] }): boolean {
  if (s.done) return false;
  return s.resumeAt !== null || !s.providers.some(setUp);
}

/** Ends the welcome, finished or skipped alike. */
export function finishWelcome() {
  welcomeDone.set(true);
  welcomeResume.set('');
}

/** Why a key was not saved: no key, a failed check or a local save failure. */
export type ConnectFailure = Exclude<KeyCheck, 'valid'> | 'empty' | 'private' | ProviderSaveFailure;
export type ConnectResult = { ok: true } | { ok: false; reason: ConnectFailure };

export interface ConnectDeps {
  current?(): boolean;
  /** Asks the provider about the key (chat_check_provider_key); saves nothing. */
  check(vendor: string, key: string): Promise<KeyCheck>;
  /** Saves the key and enables the provider (chat_save_provider). */
  save(vendor: string, key: string): Promise<void>;
}

/**
 * What "Check and continue" saves for a provider. A save replaces its settings, so the address and
 * the models already set stay: without them the key was checked at the saved address and the
 * chats then went to the provider's default one.
 */
export function serviceSave(vendor: string, key: string, kept: ProviderView['settings'] | undefined) {
  return { vendor, enabled: true, apiKey: key, baseUrl: kept?.baseUrl ?? null, customModels: kept?.customModels ?? [], ...(vendor === 'mistral' ? { useCheckedModels: true } : {}) };
}

/** Checks `key` with `vendor` and saves it only when the provider accepts it. */
export async function connectService(deps: ConnectDeps, vendor: string, key: string): Promise<ConnectResult> {
  const trimmed = key.trim();
  if (!trimmed) return { ok: false, reason: 'empty' };
  let answer: KeyCheck;
  try {
    answer = await deps.check(vendor, trimmed);
  } catch {
    return { ok: false, reason: 'failed' };
  }
  if (deps.current && !deps.current()) return { ok: false, reason: 'failed' };
  if (answer === 'unsupported' && vendor === 'mistral') return { ok: false, reason: 'private' };
  if (answer !== 'valid') return { ok: false, reason: answer };
  try {
    await deps.save(vendor, trimmed);
  } catch (error) {
    return { ok: false, reason: providerSaveFailure(error) };
  }
  return { ok: true };
}

/** What the welcome says for each reason a key was not saved. */
export const CONNECT_MESSAGE: Record<ConnectFailure, string> = {
  ...PROVIDER_SAVE_MESSAGE,
  private: 'Blocked by Private: this model server is outside this computer.',
  empty: 'Paste the key first.',
  refused: 'The service refused this key. Check that you copied all of it, or create a new one.',
  unreachable: 'Could not reach the service. Check your internet connection and try again.',
  failed: 'The service answered with an error. Try again in a moment, or set it up later in Settings.',
  unsupported: 'This service’s key cannot be checked here; set it up in Settings → Model.',
};

export const NO_MISTRAL_CHAT = 'Key saved. Mistral listed no models that support both chat and tools.';
export const MISTRAL_UNAVAILABLE = 'This Mistral model is unavailable for chat. Choose another model in Settings.';

/** The home screen's first suggestion for each place. */
export const PLACE_SUGGESTION: Record<Place, string> = {
  personal: 'Plan a week of simple dinners',
  work: 'Draft a clear email to my team about a delay',
  study: 'Make a study plan for my next exam',
};

/** A suggestion on the home screen: an icon and the message it puts in the message box. */
export interface Suggestion {
  icon: string;
  text: string;
}

/**
 * The four everyday tasks the home screen suggests when the place is unknown (report 04 Q10):
 * the three places' own suggestions and one for anyone.
 */
const EVERYDAY: readonly Suggestion[] = [
  { icon: 'file', text: PLACE_SUGGESTION.work },
  { icon: 'sparkle', text: PLACE_SUGGESTION.personal },
  { icon: 'book', text: PLACE_SUGGESTION.study },
  { icon: 'chat', text: 'Explain a concept like I am new to it' },
];

/** Exactly four suggestions; the place's own leads when the welcome's first step was answered. */
export function homeSuggestions(place: Place | ''): Suggestion[] {
  if (!place) return [...EVERYDAY];
  const lead = EVERYDAY.find((s) => s.text === PLACE_SUGGESTION[place])!;
  return [lead, ...EVERYDAY.filter((s) => s !== lead)];
}
