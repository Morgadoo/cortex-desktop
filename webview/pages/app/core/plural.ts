/**
 * Counts in whole sentences, with each language's plural forms.
 *
 * The page is written in English and translated as it is shown (`core/i18n.ts`), so the code
 * picks one of two English sentences, `{ one, other }`, and the translation layer picks the
 * language's own form: a translation of the pair is one plural expression, the subset of ICU
 * MessageFormat below, whose branch `Intl.PluralRules` chooses for the count. English has two
 * forms; Arabic has six (zero, one, two, few, many, other), and French says "0 outil".
 *
 *   "{0} tools": "{0, plural, one {# ferramenta} many {# de ferramentas} other {# ferramentas}}"
 *
 * Write the forms as an object literal with `one` and `other` string literals, in that order:
 * `npm run check:i18n` finds each pair that way and checks every bundled language translates it
 * with all its forms. The `other` sentence holds the count as `{0}`.
 */
import { formatNumber } from './locale';

/** The English sentences for one and for any other count; `{0}` is the count. */
export interface PluralForms {
  one: string;
  other: string;
}

/** A plural expression read from a translation: which slot holds the count, and the branches. */
export interface PluralValue {
  slot: number;
  branches: Partial<Record<Intl.LDMLPluralRule, string>>;
}

const english = new Intl.PluralRules('en');

/**
 * The English sentence for `n`, with the count in `{0}` (as the interface's language writes
 * numbers, which `countOf` reads back) and `args` in `{1}`, `{2}`…
 */
export function plural(n: number, forms: PluralForms, ...args: (string | number)[]): string {
  const text = english.select(n) === 'one' ? forms.one : forms.other;
  return text.replace(/\{(\d+)\}/g, (slot, i: string) => (i === '0' ? formatNumber(n) : String(args[Number(i) - 1] ?? slot)));
}

const CATEGORIES = new Set(['zero', 'one', 'two', 'few', 'many', 'other']);

/**
 * Reads `{N, plural, one {…} other {…}}`; null when `value` is not one. Branch text keeps its
 * own `{n}` slots and `#`; braces inside a branch must pair up.
 */
export function parsePlural(value: string): PluralValue | null {
  const head = value.match(/^\s*\{(\d+),\s*plural\s*,/);
  if (!head || !value.trimEnd().endsWith('}')) return null;
  const body = value.trimEnd().slice(head[0].length, -1);
  const branches: PluralValue['branches'] = {};
  let i = 0;
  while (i < body.length) {
    const key = body.slice(i).match(/^\s*([a-z]+)\s*\{/);
    if (!key) {
      if (body.slice(i).trim() === '') break;
      return null;
    }
    if (!CATEGORIES.has(key[1]!)) return null;
    i += key[0].length;
    let depth = 1;
    const start = i;
    while (i < body.length && depth > 0) {
      if (body[i] === '{') depth++;
      else if (body[i] === '}') depth--;
      i++;
    }
    if (depth !== 0) return null;
    branches[key[1] as Intl.LDMLPluralRule] = body.slice(start, i - 1);
  }
  return branches.other === undefined ? null : { slot: Number(head[1]), branches };
}

const rules = new Map<string, Intl.PluralRules>();

/**
 * The plural rules of an interface language ('' is English). The interface's Portuguese is
 * European, where 0 is plural ("0 ficheiros"); plain `pt` follows Brazil's rules ("0 arquivo").
 */
function rulesOf(language: string): Intl.PluralRules {
  let r = rules.get(language);
  if (!r) {
    r = language === 'pt' ? new Intl.PluralRules('pt-PT') : new Intl.PluralRules(language || 'en');
    rules.set(language, r);
  }
  return r;
}

/** The plural category of `n` in `language` ('' is English). */
export function pluralCategory(language: string, n: number): Intl.LDMLPluralRule {
  return rulesOf(language).select(n);
}

/** The branch of `value` for `n` in `language`, `other` when the language's form is missing. */
export function pluralBranch(language: string, n: number, value: PluralValue): string {
  return value.branches[pluralCategory(language, n)] ?? value.branches.other!;
}

/**
 * The count in captured text, however a language groups its digits ("1,234", "12 345", "12.345")
 * or shortened ("12k", "1,2M"), to choose a plural form; NaN when it is not a number.
 */
export function countOf(text: string): number {
  const t = text.trim();
  if (/^\d{1,3}([.,\s]\d{3})+$/.test(t)) return Number(t.replace(/\D/g, ''));
  const short = /^(\d+(?:[.,]\d+)?)([kM])$/.exec(t);
  if (short) return Math.round(Number(short[1]!.replace(',', '.')) * (short[2] === 'M' ? 1_000_000 : 1000));
  return /^-?\d{1,3}(,\d{3})*(\.\d+)?$|^-?\d+(\.\d+)?$/.test(t) ? Number(t.replace(/,/g, '')) : Number.NaN;
}

/** The forms `language` needs for whole counts. */
export function pluralCategoriesOf(language: string): Intl.LDMLPluralRule[] {
  return rulesOf(language).resolvedOptions().pluralCategories;
}
