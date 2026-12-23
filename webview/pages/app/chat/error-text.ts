/**
 * A failed reply's error, said for the person (audit C7): one sentence on what happened and what
 * to do, while the raw text (a file path, a system code, a provider's message) stays behind
 * "Details" and in "Copy details". Raw errors come from many layers in English, so the sentence
 * is chosen by a few well-known marks in the text, and anything else gets the general one.
 */

/**
 * What a model service's error means, as the backend writes it: the sentence, then what the service
 * said in parentheses. Listed so the string catalog carries them; a Rust test in `ui_language.rs`
 * checks they are the ones in `cortex-kernel/src/provider_error.rs`.
 */
export const PROVIDER_SENTENCES = [
  'The provider refused the API key; check it in Settings → Model.',
  'The provider account is out of credit.',
  'The provider is limiting requests; wait a moment and continue.',
  'The provider has no access to this model right now.',
  'This account is not allowed to use this model; pick another model.',
  'The provider does not offer this model in your country or region.',
  'The provider blocked this request under its content rules; change it and try again.',
  'The provider refused this request; check that your account has access to this model.',
  'The provider’s service is having trouble; wait a moment and continue.',
  'This chat is too long for this model; start a new chat or pick a model with a larger window.',
  'The provider could not answer this request.',
  'The model on this computer stopped. Press Continue to start it again; if it keeps stopping, pick a smaller model.',
  'The model on this computer did not start. Press Continue to try again; if it still does not start, pick a smaller model.',
  'The model server on this computer is not answering. Check that it is running, then press Continue.',
  'The model server on this computer refused the key; check it in Settings → Model.',
  'The model on this computer could not answer this request. Press Continue to try again, or pick another model.',
] as const;

/** A notice that the reply moved to the backup model: why, then which one. */
export const FALLBACK_NOTICE = '{0} The reply is continuing with {1}.';

/** A service's error split into the app's sentence and the service's own words; `null` for any other error. */
export function providerError(raw: string): { said: string; detail: string } | null {
  const said = PROVIDER_SENTENCES.find((s) => raw === s || (raw.startsWith(`${s} (`) && raw.endsWith(')')));
  return said ? { said, detail: raw.slice(said.length + 2, -1) } : null;
}

/** What kind of failure an error is, as far as the person can act on it. */
export type ErrorKind = 'diskFull' | 'offline' | 'busy' | 'other';

/** Marks of each kind, checked in this order; the first that matches wins. */
const MARKS: Record<Exclude<ErrorKind, 'other'>, RegExp> = {
  // ENOSPC is 28 on Linux and macOS, EDQUOT 122 on Linux and 69 on macOS; 112 is Windows' ERROR_DISK_FULL.
  diskFull: /no space left|disk (?:quota|is full|full)|os error (?:28|122|69|112)\b/i,
  busy: /\b429\b|\b529\b|rate.?limit|overloaded|too many requests/i,
  // A connection that drops in the middle of a reply reads "error decoding response body" or "Stream ended".
  offline: /decoding response body|\bstream ended\b|error sending request|connection (?:refused|reset|closed)|\bdns\b|timed out|sent nothing for|reply ended before|network is unreachable|could not connect|failed to connect/i,
};

/** Text only a developer reads: a file path, a system code, JSON, a stack or a long dump. */
const TECHNICAL = /(?:^|[\s(])(?:\/|[A-Za-z]:\\)\S+|os error \d+|[{}]|\bat \S+:\d+|error\[|\bE[A-Z]{3,}\b/;

export function errorKind(raw: string): ErrorKind {
  const found = (Object.keys(MARKS) as (keyof typeof MARKS)[]).find((kind) => MARKS[kind].test(raw));
  return found ?? 'other';
}

/**
 * The one sentence for an error: what happened and what to do. An error of no known kind that is
 * already plain (one written for the person) is said as it is.
 */
export function errorText(raw: string): string {
  const provider = providerError(raw);
  if (provider) return provider.said;
  switch (errorKind(raw)) {
    case 'diskFull':
      return 'The disk is full, so the chat could not be saved. Free some space, then press Continue.';
    case 'busy':
      return 'The model’s provider is busy or out of quota. Wait a moment, then press Continue.';
    case 'offline':
      return 'The model could not be reached. Check your connection, then press Continue.';
    case 'other':
      return raw.length <= 200 && !TECHNICAL.test(raw) ? raw : 'Something went wrong while answering. Press Continue to try again.';
  }
}
