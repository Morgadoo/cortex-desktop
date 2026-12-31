/**
 * The interface in other languages (LibreChat's multilingual UI).
 *
 * The page is written in English; this layer swaps each piece of interface text for its
 * translation as it appears, text nodes and the placeholder, title and aria-label attributes
 * alike. It only replaces text from the app's own string catalog (`src-tauri/i18n/catalog.json`,
 * built from this folder's source), exactly or as a template with `{0}`-style slots, so what
 * users wrote is never changed, and it stays out of answers, messages, titles and code.
 */
import { tauriInvoke } from '../../../shared/tauri';
import { countOf, type PluralValue, parsePlural, pluralBranch } from './plural';
import { perfCount } from './perf';
import { interfaceLanguage, money, setSystemClock } from './locale';
import type { SystemClock } from './generated/ipc';
import { textPref } from './prefs';

/** Where the chosen language is kept; the small windows watch it for a change. */
export const LANGUAGE_KEY = 'cortex.uiLanguage';

/** Where text belongs to the user or the model: never translated. */
const USER_TEXT = [
  '.markdown',
  '.bubble',
  'pre',
  'code',
  '[data-syntax]',
  'textarea',
  '[contenteditable]',
  '.conv-title',
  '.conv-link',
  '.doc-name',
  '.canvas-title',
  '.check-item',
  '.step-hint',
  '.output-title',
  '.skill-name',
  '.result-title',
  '.preview-body',
  '.source-title',
  '.source-snippet',
  '.run-title',
  '.crumb-title',
  '.cite-card-title',
  '.chat-title-static',
  '.cal-title',
  '.agent-title',
  '.agent-name',
  '.agent-role',
  '.org-node-text',
  '.doc-preview',
  '.search-card',
  '.step-content',
  '.worker-title',
  '.root-path',
  '.mono',
  '.no-translate',
  'iframe',
  'script',
  'style',
].join(',');

/**
 * The app's own text inside one of those: a row's "More" button, a tool step's "Details". These
 * are translated like the rest of the interface (only they, not what is around them).
 *
 * Controls need no mark: a model's Markdown may not hold a button (`ui/markdown.ts` forbids the
 * tag), so every button in it is the app's, and so is every step badge.
 */
const APP_TEXT = '.app-text, .row-more, .step-badge, .markdown button';

const ATTRS = ['placeholder', 'title', 'aria-label'] as const;

interface Template {
  re: RegExp;
  out: string;
  /** A plural translation: its branches (each in `out`'s form) and the capture with the count. */
  plural?: { at: number; value: PluralValue };
  /** The longest fixed part, for a quick check before the expression runs. */
  hint: string;
  /** How much fixed text it has: the more, the more specific. */
  fixed: number;
  /** The captures that are amounts of money: a slot right after a dollar sign. */
  amounts: ReadonlySet<number>;
}

let exact = new Map<string, string>();
/** Every translation as written, templates included, for `sentence()`. */
let written = new Map<string, string>();
let templates: Template[] = [];
let active = false;
/** The language loaded, for its plural rules. */
let current = '';
/** What each node said in English, so a node re-rendered in English is translated again. */
const shown = new WeakMap<Node, string>();

/** The chosen language code; '' is English, 'auto' follows the system. */
const language = textPref(LANGUAGE_KEY);

export function storedLanguage(): string {
  return language.get() ?? 'auto';
}

export function setStoredLanguage(code: string) {
  language.set(code);
}

/** The language asked for: the stored choice, or the system's. '' and 'en' are English. */
export function wantedLanguage(): string {
  const stored = storedLanguage();
  return stored === 'auto' ? (navigator.language || 'en').slice(0, 2).toLowerCase() : stored;
}

/** The language to show: the one asked for, when it is offered. */
export function effectiveLanguage(offered: string[]): string {
  const wanted = wantedLanguage();
  return offered.includes(wanted) ? wanted : '';
}

const escapeRegExp = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

/** Builds the lookups for `code` from English → translation; keys with `{n}` become templates. */
export function load(map: Record<string, string>, code = current) {
  current = code;
  written = new Map(Object.entries(map));
  exact = new Map();
  templates = [];
  for (const [en, tr] of Object.entries(map)) {
    const plural = parsePlural(tr);
    if (!/\{\d+\}/.test(en)) {
      // An English "one" sentence with no count ("Opened once") stands for 1.
      exact.set(en, plural ? pluralBranch(code, 1, plural).replace(/#/g, '1') : tr);
      continue;
    }
    const parts = en.split(/(\{\d+\})/);
    const order: number[] = [];
    const amounts = new Set<number>();
    const source = parts.map((p, i) => {
      const slot = p.match(/^\{(\d+)\}$/);
      if (!slot) return escapeRegExp(p);
      if (parts[i - 1]?.endsWith('$')) amounts.add(order.length);
      order.push(Number(slot[1]));
      return '(.+?)';
    });
    const hint = parts.filter((p) => !/^\{\d+\}$/.test(p)).sort((a, b) => b.length - a.length)[0] ?? '';
    // A template that is all slots ("{0}{1}") would match anything.
    if (hint.replace(/[^A-Za-z]/g, '').length < 2) continue;
    // The translation names slots by number; captures come in the English order. An amount brings
    // its own dollar sign, where the language puts it.
    const slots = (text: string) =>
      text.replace(/(\$\s?)?\{(\d+)\}(\s?\$)?/g, (_, before: string | undefined, n: string, after: string | undefined) => {
        const at = order.indexOf(Number(n));
        const mark = `\u0000${at}\u0000`;
        return amounts.has(at) ? mark : (before ?? '') + mark + (after ?? '');
      });
    const at = plural ? order.indexOf(plural.slot) : -1;
    // A plural sentence without its count ("Added the tool server {1}") is the "one" sentence.
    const out = plural && at < 0 ? pluralBranch(code, 1, plural).replace(/#/g, '1') : tr;
    const template: Template = { re: new RegExp(`^${source.join('')}$`, 's'), out: slots(out), hint, fixed: parts.filter((p) => !/^\{\d+\}$/.test(p)).join('').length, amounts };
    if (plural && at >= 0) {
      const branches = Object.fromEntries(Object.entries(plural.branches).map(([k, v]) => [k, slots(v.replace(/#/g, `{${plural.slot}}`))]));
      template.plural = { at, value: { slot: at, branches } };
    }
    templates.push(template);
  }
  // The most specific template first: "Version {0} of {1}" before "Version {0}", which would
  // also match "Version 2 of 2" and leave "2 of 2" untranslated.
  templates.sort((a, b) => b.fixed - a.fixed);
}

/** The translation of one piece of interface text, or null when it is not catalog text. */
export function translate(text: string): string | null {
  const trimmed = text.trim();
  if (!trimmed || !/[A-Za-z]/.test(trimmed)) return null;
  const lead = text.slice(0, text.indexOf(trimmed[0]!));
  const tail = text.slice(text.lastIndexOf(trimmed[trimmed.length - 1]!) + 1);
  const hit = exact.get(trimmed);
  if (hit !== undefined) return lead + hit + tail;
  for (const t of templates) {
    if (!trimmed.includes(t.hint)) continue;
    const m = trimmed.match(t.re);
    if (!m) continue;
    // Inserted pieces may be interface text themselves ("Delete {0}" with a translated noun).
    const caps = m.slice(1).map((c, i) => (t.amounts.has(i) && /^\d+(\.\d+)?$/.test(c) ? money(Number(c), true) : (exact.get(c) ?? c)));
    // A second DOM pass can see translated text like “Novo chat” in the {0} chat template.
    const count = t.plural ? countOf(m[t.plural.at + 1]!) : 0;
    if (!Number.isFinite(count)) continue;
    const out = t.plural ? pluralBranch(current, count, t.plural.value) : t.out;
    return lead + out.replace(/\u0000(\d+)\u0000/g, (_, i: string) => caps[Number(i)] ?? '') + tail;
  }
  return null;
}

/** A failure as shown: the backend may put a file's name before the sentence, `report.docx: …`. */
export function translateFailure(text: string): string {
  const at = text.lastIndexOf(': ') + 1;
  return translate(text) ?? text.slice(0, at) + (translate(text.slice(at)) ?? text.slice(at));
}

/**
 * A sentence with elements in its slots ("Ready for a session in {0}?" with a button): the
 * pieces of its translation, or of the English when there is none, with `nodes` in place. The
 * text pieces are already translated, so the page's walk leaves them as they are.
 */
export function sentence(template: string, ...nodes: (Node | string)[]): (Node | string)[] {
  const text = written.get(template) ?? template;
  return text
    .split(/(\{\d+\})/)
    .filter((p) => p !== '')
    .map((p) => {
      const slot = p.match(/^\{(\d+)\}$/);
      return slot ? (nodes[Number(slot[1])] ?? p) : p;
    });
}

function userText(el: Element | null): boolean {
  const owner = el?.closest(`${APP_TEXT}, ${USER_TEXT}`);
  return !!owner && !owner.matches(APP_TEXT);
}

/** The app's own text under `root`, which the walk below skips with the user text around it. */
function walkAppText(root: Element) {
  const marked = [...root.querySelectorAll(APP_TEXT)];
  if (root.matches(APP_TEXT)) marked.push(root);
  for (const el of marked) {
    translateAttrs(el);
    for (const child of el.childNodes) if (child.nodeType === Node.TEXT_NODE) translateText(child as Text);
  }
}

export function translateText(node: Text) {
  perfCount('translated');
  const now = node.data;
  if (shown.get(node) === now) return;
  if (userText(node.parentElement)) return;
  const out = translate(now);
  if (out !== null && out !== now) {
    node.data = out;
    shown.set(node, out);
  }
}

function translateAttrs(el: Element) {
  // A citation's text may name what the person has; its tooltip is the app's.
  if (userText(el) && !el.matches('.cite') && !(el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement)) return;
  for (const name of ATTRS) {
    const v = el.getAttribute(name);
    if (!v) continue;
    const out = translate(v);
    if (out !== null && out !== v) el.setAttribute(name, out);
  }
}

/** Whether a text node sits in user or model text (a streamed answer's new words, say). */
function inUserText(node: Node): boolean {
  return userText(node.parentElement);
}

function walk(root: Node) {
  if (root.nodeType === Node.TEXT_NODE) return inUserText(root) ? undefined : translateText(root as Text);
  if (!(root instanceof Element)) return;
  // A block added inside user or model text (a streaming answer adds its Markdown blocks one by
  // one into a `.markdown` element): only the app's own text marked inside it, without a walk.
  if (!(root instanceof HTMLInputElement || root instanceof HTMLTextAreaElement) && !root.matches(USER_TEXT) && userText(root)) return walkAppText(root);
  translateAttrs(root);
  walkAppText(root);
  if (root.matches(USER_TEXT) && !(root instanceof HTMLInputElement)) return;
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT | NodeFilter.SHOW_ELEMENT, {
    acceptNode: (n) => (n instanceof Element && n.matches(USER_TEXT) && !(n instanceof HTMLInputElement) && !(n instanceof HTMLTextAreaElement) ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT),
  });
  for (let n = walker.nextNode(); n; n = walker.nextNode()) {
    if (n.nodeType === Node.TEXT_NODE) translateText(n as Text);
    else translateAttrs(n as Element);
  }
}

/** Starts translating the page into `code` with `map`; English needs nothing. */
export function start(code: string, map: Record<string, string>) {
  document.documentElement.lang = code || 'en';
  // Arabic and Hebrew read right to left: the layout mirrors (LibreChat's RTL support).
  document.documentElement.dir = ['ar', 'he', 'fa', 'ur'].includes(code) ? 'rtl' : 'ltr';
  if (!code || !Object.keys(map).length) return;
  load(map, code);
  if (active) return walk(document.body);
  active = true;
  walk(document.body);
  new MutationObserver((records) => {
    for (const r of records) {
      // Streaming splits the answer's text nodes to fade new words in: not interface text.
      if (r.type === 'characterData') {
        if (!inUserText(r.target)) translateText(r.target as Text);
      } else if (r.type === 'attributes') translateAttrs(r.target as Element);
      else r.addedNodes.forEach(walk);
    }
  }).observe(document.body, { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: [...ATTRS] });
}

export { interfaceLanguage };

/** The interface's language and the computer's clock, read at startup. */
export async function startUiLanguage() {
  // Times read right without it too, as the language has them.
  await tauriInvoke<SystemClock>('chat_system_clock').then(setSystemClock, () => undefined);
  try {
    const offered = (await tauriInvoke<[string, string][]>('chat_ui_languages')).map(([c]) => c);
    const code = effectiveLanguage(offered);
    // Asked in English too: the backend keeps the language shown, for what it writes on its own.
    const translations = await tauriInvoke<Record<string, string>>('chat_ui_translations', { code });
    if (code) start(code, translations);
  } catch {
    /* English, as written */
  }
}
