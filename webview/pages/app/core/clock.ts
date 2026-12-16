/**
 * Times as the user reads them: the clock they chose (12 or 24 hours), the greeting and how
 * long ago. Each is a whole sentence, so every language translates it in its own word order.
 */
import { plural } from './plural';
import { textPref } from './prefs';

/** Hours and minutes, on the user's clock; empty for no time. */
export function timeLabel(at: string | number | Date | null | undefined): string {
  if (at === null || at === undefined || at === '') return '';
  return new Date(at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', hour12: clockHour12() });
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

/** The clock the user chose (Settings → Appearance): undefined follows the system's language. */
const clock = textPref('cortex.clock');

export function clockHour12(): boolean | undefined {
  const v = clock.get();
  return v === '12' ? true : v === '24' ? false : undefined;
}

export function setClock(v: 'auto' | '12' | '24') {
  clock.set(v === 'auto' ? null : v);
}
