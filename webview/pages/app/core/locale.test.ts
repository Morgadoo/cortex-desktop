import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import test from 'node:test';
import pt from '../../../../src-tauri/i18n/pt.json';
import { compactCount, fileSize } from './format';
import { load, translate } from './i18n';
import { clockTime, dateTime, formatNumber, formatWhen, localeOf, money, setSystemClock, shortDate } from './locale';
import { plural } from './plural';

const at = new Date(2026, 11, 23, 14, 5);
/** A Node built with English only skips what the window's engine writes in other languages. */
const has = (...locales: string[]) => Intl.DateTimeFormat.supportedLocalesOf(locales).length === locales.length;

/** Runs `check` as the page is in `language` on a computer whose clock says `clock`. */
function shownIn(language: string, clock: { region?: string; hours24?: boolean }, check: () => void) {
  const scope = globalThis as { document?: unknown };
  const before = scope.document;
  scope.document = { documentElement: { lang: language } };
  setSystemClock({ region: clock.region ?? null, hours24: clock.hours24 ?? null });
  try {
    check();
  } finally {
    scope.document = before;
    setSystemClock({ region: null, hours24: null });
  }
}

test('the interface’s language decides, and the computer’s region only when it speaks it', () => {
  shownIn('pt', {}, () => assert.equal(localeOf(), 'pt-PT'));
  shownIn('pt', { region: 'en-US' }, () => assert.equal(localeOf(), 'pt-PT'));
  shownIn('en', { region: 'en-GB' }, () => {
    if (has('en-GB')) assert.equal(localeOf(), 'en-GB');
  });
  shownIn('en', { region: 'not a region' }, () => assert.equal(localeOf(), 'en'));
  if (has('pt-BR')) shownIn('pt', { region: 'pt-BR' }, () => assert.equal(localeOf(), 'pt-BR'));
  // Arabic with the digits the rest of the interface uses.
  shownIn('ar', {}, () => assert.equal(localeOf(), 'ar-u-nu-latn'));
});

test('the clock counts 12 or 24 hours as the computer does, whatever the language', () => {
  shownIn('en', {}, () => assert.equal(clockTime(at), '2:05 PM'));
  shownIn('en', { region: 'en-US', hours24: true }, () => {
    assert.equal(clockTime(at), '14:05');
    assert.match(dateTime(at), /14:05$/);
    assert.equal(clockTime(new Date(2026, 11, 23, 0, 5)), '00:05');
  });
  shownIn('en', { hours24: false }, () => assert.equal(clockTime(at), '2:05 PM'));
  // Nothing chosen: what is usual where the computer is, even for an interface in another language.
  if (has('de-DE')) shownIn('en', { region: 'de-DE' }, () => assert.equal(clockTime(at), '14:05'));
  if (has('pt-PT')) shownIn('pt', {}, () => assert.equal(clockTime(at), '14:05'));
  // A day alone has no hours to count.
  shownIn('en', { hours24: true }, () => assert.equal(shortDate(at), '12/23/2026'));
});

test('money says when it is less than one cent, and leaves out empty cents only when asked', () => {
  assert.equal(money(1.2), '$1.20');
  assert.equal(money(0), '$0.00');
  assert.equal(money(0.0031), '< $0.01');
  assert.equal(money(0.006), '$0.01');
  assert.equal(money(15, true), '$15');
  assert.equal(money(1.5, true), '$1.50');
  assert.equal(money(2, false, 'EUR'), '€2.00');
  if (has('pt-PT')) shownIn('pt', {}, () => assert.equal(money(1.2).replace(/\s/g, ' '), '1,20 $'));
});

test('a price inside a sentence is written as the language has it', () => {
  load(pt as Record<string, string>, 'pt');
  shownIn('pt', {}, () => {
    assert.equal(translate('Budget: $20.00.'), `Orçamento: ${money(20, true)}.`);
    assert.equal(translate('Reached $5 (spent $5.2). Still working. Press Esc to stop.'), `Atingiu o limite de ${money(5, true)} (gastou ${money(5.2)}). Continua a trabalhar. Podes parar com Esc.`);
    assert.equal(translate(`${money(0.4)} of $15.00`), `${money(0.4)} de ${money(15, true)}`);
    assert.equal(translate(`${money(0.001)} this month`), `${money(0.001)} este mês`);
  });
  // A dollar sign in front of something else stays where it is.
  // biome-ignore lint/suspicious/noTemplateCurlyInString: a translation's slot.
  load({ 'Costs ${0} today': 'Custa ${0} hoje' }, 'pt');
  assert.equal(translate('Costs $little today'), 'Custa little hoje');
});

test('a count keeps its plural form however its digits are written', () => {
  load(pt as Record<string, string>, 'pt');
  assert.equal(translate(plural(1234, { one: '{0} chat', other: '{0} chats' })), '1,234 chats');
  for (const count of ['1,234', '12 345', '12\u00a0345', '12.345', compactCount(12_000), compactCount(1_200_000)]) assert.equal(translate(`${count} characters`), `${count} caracteres`, count);
  assert.equal(formatNumber(12_345), '12,345');
  assert.equal(fileSize(6_700_000), '6.7 MB');
});

test('everything is formatted here, so no other place picks a language of its own', () => {
  const app = 'webview/pages/app';
  const files = readdirSync(app, { recursive: true, withFileTypes: true })
    .map((f) => relative(app, join(f.parentPath, f.name)))
    .filter((f) => f.endsWith('.ts') && !f.endsWith('.test.ts') && f !== join('core', 'locale.ts'));
  assert.ok(files.length > 100);
  // An English month in a note's own date format, and a check that a time zone exists.
  const allowed = new Set([join('pages', 'notes-tools.ts'), join('chat', 'widgets', 'spec.ts'), join('canvas', 'mcp-view.ts')]);
  const own = /\.toLocale(?:Date|Time)?String\(|new Intl\.(?:DateTimeFormat|NumberFormat)\(/;
  const found = files.filter((f) => !allowed.has(f) && own.test(readFileSync(join(app, f), 'utf8')));
  assert.deepEqual(found, [], 'use core/locale.ts');
});

test('a formatter asked for the day in words takes any date', () => {
  assert.equal(formatWhen(at.toISOString(), { weekday: 'long' }), 'Wednesday');
});
