/**
 * What the window says about the activity log when it cannot record, or could not for a while.
 * The refusals are the backend's (`chat/models/egress/receipt.rs`), already in the window's
 * language: they are known here so that a place with its own words for a failure shows them.
 */
import { dateTime, shortDate } from './locale';
import { translate } from './i18n';
import { plural } from './plural';

export type NotRecording = 'disk_full' | 'damaged' | 'no_key' | 'cannot_write';

export const NOT_RECORDING: Record<NotRecording, string> = {
  disk_full: 'New activity is not being recorded: the disk is full. Free some space and recording starts again.',
  damaged: 'New activity is not being recorded: the activity log is damaged. Clear the log to start again.',
  no_key: 'New activity is not being recorded: this computer gives Cortex no keychain, which the log needs. Set up or unlock a keychain (password manager), then restart Cortex.',
  cannot_write: 'New activity is not being recorded: the activity log cannot be saved. Check that the disk is not full or read-only.',
};

const REFUSALS = [
  'Cortex keeps an activity log of each time it sends sound, pictures or documents to a service, and cannot write to it now: this computer gives it no keychain. Nothing was sent. Set up or unlock a keychain (password manager) and restart Cortex, or use a model on this computer.',
  'Cortex keeps an activity log of each time it sends sound, pictures or documents to a service, and cannot write to it now: the disk is full. Nothing was sent. Free some space and try again, or use a model on this computer.',
  'Cortex keeps an activity log of each time it sends sound, pictures or documents to a service, and cannot write to it now: it is damaged. Nothing was sent. Clear the activity log and try again, or use a model on this computer.',
  'Cortex keeps an activity log of each time it sends sound, pictures or documents to a service, and cannot write to it now: it cannot be saved. Nothing was sent. Check that the disk is not full or read-only and try again, or use a model on this computer.',
];

/** The refusal in `error`, when something was not sent for want of a record; null otherwise. */
export function recordRefusal(error: unknown): string | null {
  const text = String(error);
  return REFUSALS.map((english) => translate(english) ?? english).find((shown) => text.includes(shown)) ?? null;
}

/** Between which two times activity is missing, and how many actions when known. */
export function gapSentence(since: string | null | undefined, until: string, missed: number | null | undefined): string {
  if (missed === null || missed === undefined) {
    return since ? `Some activity was not recorded between ${dateTime(since)} and ${dateTime(until)}.` : `Some activity was not recorded before ${dateTime(until)}.`;
  }
  return since
    ? plural(missed, { one: '{0} action was not recorded between {1} and {2}.', other: '{0} actions were not recorded between {1} and {2}.' }, dateTime(since), dateTime(until))
    : plural(missed, { one: '{0} action was not recorded before {1}.', other: '{0} actions were not recorded before {1}.' }, dateTime(until));
}

/** A part of the log that cannot be read, by the days of the entries around it. */
export function holeSentence(from: string | null, to: string | null): string {
  if (from && to) {
    const [first, last] = [shortDate(from), shortDate(to)];
    return first === last ? `Part of the log from ${first} cannot be read.` : `Part of the log from ${first} to ${last} cannot be read.`;
  }
  if (from) return `Part of the log after ${shortDate(from)} cannot be read.`;
  return to ? `Part of the log before ${shortDate(to)} cannot be read.` : 'Part of the log cannot be read.';
}
