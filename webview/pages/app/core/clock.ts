/** Times as the user reads them: the clock they chose (12 or 24 hours) and the greeting. */
import { textPref } from './prefs';

/** Hours and minutes, on the user's clock; empty for no time. */
export function timeLabel(at: string | number | Date | null | undefined): string {
  if (at === null || at === undefined || at === '') return '';
  return new Date(at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', hour12: clockHour12() });
}

export function greeting(name: string): string {
  const hour = new Date().getHours();
  const part = hour < 5 ? 'Good evening' : hour < 12 ? 'Good morning' : hour < 18 ? 'Good afternoon' : 'Good evening';
  return name ? `${part}, ${name}. Ready when you are` : `${part}. Ready when you are`;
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
