/**
 * Times as the user reads them: the time of day (12 or 24 hours, as the language has it), the
 * greeting and how long ago. Each is a whole sentence, so every language translates it in its own word order.
 */
import { plural } from './plural';
import { clockTime, formatWhen, localeOf, shortDate } from './locale';

/** Hours and minutes, 12 or 24 as the computer's clock counts them (`core/locale.ts`); empty for no time. */
export function timeLabel(at: string | number | Date | null | undefined): string {
  if (at === null || at === undefined || at === '') return '';
  return clockTime(at);
}

/** When a message was sent: the time for today's, with the day before it for an earlier one. */
export function sentLabel(at: string | number | Date | null | undefined, now: Date = new Date()): string {
  const time = timeLabel(at);
  if (!time) return '';
  const when = new Date(at!);
  if (when.toDateString() === now.toDateString()) return time;
  const year = when.getFullYear() === now.getFullYear() ? {} : ({ year: 'numeric' } as const);
  return `${formatWhen(when, { day: 'numeric', month: 'short', ...year })} · ${time}`;
}

/** The home page's greeting for the hour `at`, with the user's name when there is one. */
export function greeting(name: string, at: Date = new Date()): string {
  const hour = at.getHours();
  if (hour >= 5 && hour < 12) return name ? `Good morning, ${name}. Ready when you are` : 'Good morning. Ready when you are';
  if (hour >= 12 && hour < 18) return name ? `Good afternoon, ${name}. Ready when you are` : 'Good afternoon. Ready when you are';
  return name ? `Good evening, ${name}. Ready when you are` : 'Good evening. Ready when you are';
}

/** How many calendar days ago `at` was, from `now`: "Today", "Yesterday", "4 days ago". */
export function daysAgo(at: string | number | Date, now: Date = new Date()): string {
  const day = (d: Date) => Date.UTC(d.getFullYear(), d.getMonth(), d.getDate());
  const days = Math.round((day(now) - day(new Date(at))) / 86_400_000);
  if (days <= 0) return 'Today';
  if (days === 1) return 'Yesterday';
  return plural(days, { one: '{0} day ago', other: '{0} days ago' });
}

/** "Monday at 09:00", one whole sentence per weekday (Sunday first, as `Date.getDay` counts). */
const WEEKDAY_AT: ((time: string) => string)[] = [
  (time) => `Sunday at ${time}`,
  (time) => `Monday at ${time}`,
  (time) => `Tuesday at ${time}`,
  (time) => `Wednesday at ${time}`,
  (time) => `Thursday at ${time}`,
  (time) => `Friday at ${time}`,
  (time) => `Saturday at ${time}`,
];

/** "Every Monday at 09:00", one whole sentence per weekday (Monday first, as tasks count). */
const EVERY_WEEKDAY: ((time: string) => string)[] = [
  (time) => `Every Monday at ${time}`,
  (time) => `Every Tuesday at ${time}`,
  (time) => `Every Wednesday at ${time}`,
  (time) => `Every Thursday at ${time}`,
  (time) => `Every Friday at ${time}`,
  (time) => `Every Saturday at ${time}`,
  (time) => `Every Sunday at ${time}`,
];

const SHORT_DAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];

/**
 * A weekly schedule in words. `days` count from 0 (Monday). One day, the five working days and
 * the whole week each have a sentence of their own, so every language can give the weekday its
 * article and plural; other sets list the short names, each put in the interface language by
 * `shown` (the translator's lookup) before the sentence is translated.
 */
export function weeklyLabel(days: number[], time: string, shown: (text: string) => string = (t) => t): string {
  const set = [...new Set(days)].filter((d) => d >= 0 && d <= 6).sort();
  if (set.length === 1) return EVERY_WEEKDAY[set[0]!]!(time);
  if (set.length === 7) return `Every day at ${time}`;
  if (set.join() === '0,1,2,3,4') return `Every weekday at ${time}`;
  return `Weekly on ${set.map((d) => shown(SHORT_DAYS[d]!)).join(', ')} at ${time}`;
}

/**
 * A time still to come, in words (a task's next run): "Today at 18:00", "Tomorrow at 09:00", the
 * weekday within the coming week, else the day and month, each with the time.
 */
export function nextRunLabel(at: string | number | Date, now: Date = new Date()): string {
  const when = new Date(at);
  const day = (d: Date) => Date.UTC(d.getFullYear(), d.getMonth(), d.getDate());
  const days = Math.round((day(when) - day(now)) / 86_400_000);
  const time = timeLabel(when);
  if (days <= 0) return `Today at ${time}`;
  if (days === 1) return `Tomorrow at ${time}`;
  if (days < 7) return WEEKDAY_AT[when.getDay()]!(time);
  return `On ${formatWhen(when, { day: 'numeric', month: 'numeric' })} at ${time}`;
}

/**
 * A calendar day as the interface language writes it (UX audit U1-14): "17/12/2026" in
 * Portuguese, "17.12.2026" in German, "12/17/2026" in English. A day written as ISO
 * ("2026-12-17", or the start of a timestamp) is that day where the person is, not UTC midnight;
 * anything else is returned as it came.
 */
export function dateLabel(day: string, language = 'en'): string {
  const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(day);
  if (!m) return day;
  const date = new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3]));
  return shortDate(date, localeOf(language || 'en'));
}
