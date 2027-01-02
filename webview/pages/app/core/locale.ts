/**
 * How times, dates, numbers and money are written: always as the interface's language writes them
 * (change `formats-follow-language`). The computer adds two things the language cannot say: its
 * region, when it speaks that language too (Brazil's dates for a Portuguese interface there), and
 * whether its clock counts 12 or 24 hours. Every other module formats through this one, which a
 * test checks. No window needed, so it is tested on its own.
 */
import type { SystemClock } from './generated/ipc';

let system: SystemClock = { region: null, hours24: null };

/** What the computer says about its clock, read once as the app starts. */
export function setSystemClock(clock: SystemClock) {
  system = clock;
}

/**
 * The language the interface is shown in, as `i18n.ts` set it ('en' until then or in English):
 * sent with each message so chat titles are written in it (report 04 Q11).
 */
export function interfaceLanguage(): string {
  return (typeof document === 'undefined' ? '' : document.documentElement.lang) || 'en';
}

/** Whether the page's formatters know `region`. */
function known(region: string): boolean {
  try {
    return Intl.DateTimeFormat.supportedLocalesOf(region).length > 0;
  } catch {
    return false;
  }
}

/** The locale of `language`: the computer's own region of it, else the one the translation is written for. */
export function localeOf(language: string = interfaceLanguage()): string {
  const own = system.region;
  const same = own !== null && own.split('-')[0]!.toLowerCase() === language && known(own);
  const locale = same ? own : language === 'pt' ? 'pt-PT' : language;
  // The interface writes its counts in these digits in every language.
  return language === 'ar' ? [locale, 'u-nu-latn'].join('-') : locale;
}

function usualCycle(locale: string): 'h12' | 'h23' {
  return new Intl.DateTimeFormat(locale, { hour: 'numeric' }).resolvedOptions().hour12 ? 'h12' : 'h23';
}

/** 12 or 24 hours: the desktop's setting, else what is usual where the computer is, else the language's own. */
function hourCycle(): 'h12' | 'h23' | undefined {
  if (system.hours24 !== null) return system.hours24 ? 'h23' : 'h12';
  if (!system.region || !known(system.region)) return undefined;
  return usualCycle(system.region);
}

type At = string | number | Date;

/** Formatters are slow to make, and a list writes hundreds of times with the same few. */
const made = new Map<string, Intl.DateTimeFormat | Intl.NumberFormat>();

function kept<F extends Intl.DateTimeFormat | Intl.NumberFormat>(key: string, make: () => F): F {
  const known = made.get(key) as F | undefined;
  if (known) return known;
  const fresh = make();
  made.set(key, fresh);
  return fresh;
}

/** `at` with the parts `options` asks for; hours follow the computer's clock. */
export function formatWhen(at: At, options: Intl.DateTimeFormatOptions, locale = localeOf()): string {
  const cycle = options.hour || options.timeStyle ? hourCycle() : undefined;
  const all = cycle ? { ...options, hourCycle: cycle } : options;
  return kept(`${locale} ${JSON.stringify(all)}`, () => new Intl.DateTimeFormat(locale, all)).format(new Date(at));
}

/** Hours and minutes: "09:05", or "9:05 AM" where the clock has 12 hours. */
export function clockTime(at: At, timeZone?: string): string {
  const cycle = hourCycle() ?? usualCycle(localeOf());
  return formatWhen(at, { hour: cycle === 'h12' ? 'numeric' : '2-digit', minute: '2-digit', ...(timeZone ? { timeZone } : {}) });
}

/** A day in figures: "23/12/2026". */
export function shortDate(at: At, locale = localeOf()): string {
  return formatWhen(at, { day: 'numeric', month: 'numeric', year: 'numeric' }, locale);
}

/** A day in words: "23 de dezembro de 2026". */
export function longDate(at: At): string {
  return formatWhen(at, { day: 'numeric', month: 'long', year: 'numeric' });
}

/** A day and its time, for a list or a tooltip: "23/12/2026, 14:05". */
export function dateTime(at: At): string {
  return formatWhen(at, { dateStyle: 'medium', timeStyle: 'short' });
}

/** A number with the language's separators, with up to `digits` decimals. */
export function formatNumber(n: number, digits = 0, fixed = false, locale = localeOf()): string {
  const least = fixed ? digits : 0;
  return kept(`${locale} ${least}-${digits}`, () => new Intl.NumberFormat(locale, { maximumFractionDigits: digits, minimumFractionDigits: least })).format(n);
}

/** A share of a whole: "12.5%", "12,5 %". */
export function formatShare(ratio: number, locale = localeOf()): string {
  return kept(`${locale} %`, () => new Intl.NumberFormat(locale, { style: 'percent', minimumFractionDigits: 1, maximumFractionDigits: 1 })).format(ratio);
}

/** A share with no decimals, for a quick look: "45%". A small one says so instead of reading as nothing. */
export function wholeShare(ratio: number): string {
  const locale = localeOf();
  const format = kept(`${locale} %0`, () => new Intl.NumberFormat(locale, { style: 'percent', maximumFractionDigits: 0 }));
  return ratio > 0 && ratio < 0.005 ? `< ${format.format(0.01)}` : format.format(ratio);
}

/**
 * An amount of money: "$1.20", "1,20 $". US dollars, as every price here, unless an external agent
 * reported another `currency`. A cost below one cent says so instead of reading as nothing.
 * `round` leaves out empty cents ("$15"). In Arabic the amount ends in "US$", and the mark after it
 * keeps the "$" on its side of the letters.
 */
export function money(amount: number, round = false, currency = 'USD'): string {
  const locale = localeOf();
  const digits = round && Number.isInteger(amount) ? 0 : 2;
  const format = kept(`${locale} ${currency}${digits}`, () => new Intl.NumberFormat(locale, { style: 'currency', currency, currencyDisplay: 'narrowSymbol', minimumFractionDigits: digits, maximumFractionDigits: digits }));
  const text = amount > 0 && amount < 0.005 ? `< ${format.format(0.01)}` : format.format(amount);
  return text.endsWith('US$') ? `${text}\u200e` : text;
}
