/**
 * A failed reply's error, said for the person (audit C7): one sentence on what happened and what
 * to do, while the raw text (a file path, a system code, a provider's message) stays behind
 * "Details" and in "Copy details". Raw errors come from many layers in English, so the sentence
 * is chosen by a few well-known marks in the text, and anything else gets the general one.
 */

/** What kind of failure an error is, as far as the person can act on it. */
export type ErrorKind = 'diskFull' | 'offline' | 'busy' | 'other';

/** Marks of each kind, checked in this order; the first that matches wins. */
const MARKS: Record<Exclude<ErrorKind, 'other'>, RegExp> = {
  // ENOSPC is 28 on Linux and macOS, EDQUOT 122 on Linux and 69 on macOS; 112 is Windows' ERROR_DISK_FULL.
  diskFull: /no space left|disk (?:quota|is full|full)|os error (?:28|122|69|112)\b/i,
  busy: /\b429\b|\b529\b|rate.?limit|overloaded|too many requests/i,
  offline: /error sending request|connection (?:refused|reset|closed)|\bdns\b|timed out|network is unreachable|could not connect|failed to connect/i,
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
