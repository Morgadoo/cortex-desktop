/**
 * Times as the user reads them: the time of day (12 or 24 hours, as the language has it), the
 * greeting and how long ago. Each is a whole sentence, so every language translates it in its own word order.
 */
import { plural } from './plural';

/** Hours and minutes, in the language's 12- or 24-hour convention; empty for no time. */
export function timeLabel(at: string | number | Date | null | undefined): string {
  if (at === null || at === undefined || at === '') return '';
  return new Date(at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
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
  return `On ${when.toLocaleDateString([], { day: 'numeric', month: 'numeric' })} at ${time}`;
}
