// The interface's source as the string tools read it: which files hold interface text, the
// string and template literals in them, and which of those are text rather than code. Shared by
// ui-strings.mjs (the catalog) and check-i18n.mjs (the rule against sentences built from pieces).

import { readdirSync } from 'node:fs';
import { join, relative } from 'node:path';

// Property names whose values are never shown as text.
const CODE_PROPS = new Set([
  'class',
  'id',
  'type',
  'href',
  'src',
  'role',
  'key',
  'kind',
  'icon',
  'variant',
  'size',
  'mode',
  'page',
  'style',
  'value',
  'autocomplete',
  'name',
  'for',
  'rel',
  'target',
  'accept',
  'inputmode',
  'lang',
  'dir',
  'method',
  'tag',
  'language',
  'mime',
  'format',
  'engine',
  'transport',
  'vendor',
  'reference',
  'theme',
  'accent',
  'color',
  'fill',
  'stroke',
  'd',
  'viewBox',
  'transform',
  'width',
  'height',
  'min',
  'max',
  'step',
  'rows',
  'cols',
  'pattern',
  'sandbox',
  'allow',
  'loading',
  'decoding',
  'draggable',
  'spellcheck',
  'wrap',
  // How a price is written (`core/locale.ts`).
  'currency',
  'currencyDisplay',
  // An instruction sent to a model, in English whatever the interface language.
  'instruction',
]);
// Calls whose string arguments are never shown as text.
const CODE_CALLS = new Set([
  'tauriInvoke',
  'call',
  'callQuiet',
  'icon',
  'querySelector',
  'querySelectorAll',
  'getElementById',
  'closest',
  'matches',
  'addEventListener',
  'removeEventListener',
  'getItem',
  'setItem',
  'removeItem',
  'listen',
  'emit',
  'createElement',
  'setAttribute',
  'getAttribute',
  'removeAttribute',
  'hasAttribute',
  'toggleAttribute',
  'add',
  'remove',
  'toggle',
  'contains',
  'startsWith',
  'endsWith',
  'includes',
  'split',
  'join',
  'replace',
  'replaceAll',
  'match',
  'test',
  'indexOf',
  'lastIndexOf',
  'padStart',
  'padEnd',
  'require',
  'import',
  'fetch',
  'postMessage',
  // Tiptap: node and mark names (the document editor's toolbar state).
  'isActive',
  'execCommand',
  'getPropertyValue',
  'setProperty',
  'navigate',
  'localeCompare',
  'toLocaleString',
  'toLocaleDateString',
  'toLocaleTimeString',
  'RegExp',
  'Intl',
  'DateTimeFormat',
  'NumberFormat',
  'PluralRules',
  'Blob',
  'File',
  'Event',
  'CustomEvent',
  'dispatchEvent',
  'insertAdjacentHTML',
  'animate',
  'scrollIntoView',
  'focus',
  'h',
  'svgEl',
  'logError',
  'console',
  'flag',
  'choice',
  'textPref',
  'number',
  'json',
]);

// Single lowercase words that are shown as text (the rule below takes such words for keys).
const WORDS = new Set(['reasoning', 'model', 'sandboxed']);

export function looksLikeText(s) {
  const t = s.trim();
  if (WORDS.has(t)) return true;
  if (t.length < 2 || t.length > 600) return false;
  if (!/[A-Za-z]{2}/.test(t)) return false;
  if (/^(oklch|rgba?|hsla?|color-mix|calc|var|url)\(/.test(t)) return false;
  if (/^[a-z0-9_.:/#-]+$/.test(t)) return false; // identifiers, classes, paths, events
  if (/^[A-Z0-9_]+$/.test(t) && t.length > 3 && !t.includes(' ')) return false; // CONSTANTS
  if (/^(https?|cortex|data|blob|tauri|file|mailto):/.test(t)) return false;
  if (/[{};]\s*$|=>|^\s*[.#[]|^<\w|\bvar\(--|^\d+(px|em|rem|%)/.test(t)) return false; // code, CSS, HTML
  if (/^[a-z]+(-[a-z]+)+( [a-z]+(-[a-z]+)*)*$/.test(t)) return false; // "btn btn-primary"
  if (!/[A-Z]/.test(t) && !t.includes(' ')) return false; // single lowercase words are usually keys
  return true;
}

/**
 * The string and template literals of a source file, each with the code just before it and
 * just after it (strings blanked), for telling text from code; `at` is where it starts, and a
 * template's `slots` are the sources of its `${…}`. A small scanner: it knows
 * comments, regular expression literals and nested template expressions, enough for this code.
 */
export function literals(src) {
  const found = [];
  let code = ''; // the code so far, with literals blanked, for looking back
  let i = 0;
  const regexAllowed = () => /(^|[(,=:[!&|?{};+\-*%<>~^]|\breturn|\btypeof|\bcase|\bdo|\belse|=>)\s*$/.test(code);
  const readString = (q) => {
    let s = '';
    i++;
    while (i < src.length && src[i] !== q) {
      if (src[i] === '\\') {
        const n = src[i + 1];
        s += n === 'n' ? '\n' : n === 't' ? '\t' : n;
        i += 2;
      } else s += src[i++];
    }
    i++;
    return s;
  };
  // A template literal from its backquote; returns its text with {n} for each ${…}, and keeps
  // each ${…}'s source in `slots`.
  let slots = [];
  const readTemplate = () => {
    let s = '';
    let n = 0;
    i++;
    while (i < src.length && src[i] !== '`') {
      if (src[i] === '\\') {
        s += src[i + 1] === 'n' ? '\n' : src[i + 1];
        i += 2;
      } else if (src[i] === '$' && src[i + 1] === '{') {
        i += 2;
        const before = code;
        const from = i;
        scan('}');
        code = before;
        slots.push(src.slice(from, i - 1));
        s += `{${n++}}`;
      } else s += src[i++];
    }
    i++;
    return s;
  };
  const scan = (until) => {
    let depth = 0;
    while (i < src.length) {
      const c = src[i];
      if (until && depth === 0 && c === until) {
        i++;
        return;
      }
      if (c === '/' && src[i + 1] === '/') {
        while (i < src.length && src[i] !== '\n') i++;
      } else if (c === '/' && src[i + 1] === '*') {
        i = src.indexOf('*/', i + 2) + 2;
        if (i < 2) i = src.length;
      } else if (c === '/' && regexAllowed()) {
        i++;
        let inClass = false;
        while (i < src.length && (src[i] !== '/' || inClass)) {
          if (src[i] === '\\') i++;
          else if (src[i] === '[') inClass = true;
          else if (src[i] === ']') inClass = false;
          i++;
        }
        i++;
        while (/[a-z]/.test(src[i] ?? '')) i++;
        code += ' /re/ ';
      } else if (c === '"' || c === "'" || c === '`') {
        const before = code;
        const at = i;
        const outer = slots;
        slots = [];
        const text = c === '`' ? readTemplate() : readString(c);
        const entry = { text, at, slots, before: before.slice(-80), after: '' };
        slots = outer;
        found.push(entry);
        code = `${before} "" `;
        entry.afterAt = i;
      } else {
        if (c === '{' || c === '(' || c === '[') depth++;
        if (c === '}' || c === ')' || c === ']') depth--;
        code += c;
        i++;
      }
    }
  };
  scan(null);
  for (const e of found) e.after = src.slice(e.afterAt, e.afterAt + 12);
  return found;
}

export function isCode({ before, after }) {
  const b = before.replace(/\s+/g, ' ');
  if (/\b(import|from|export \* from)\s*$/.test(b) || /\brequire\(\s*$/.test(b)) return true;
  if (/(===|!==|==|!=|\bcase)\s*$/.test(b) || /^\s*(===|!==|==|!=)/.test(after)) return true;
  if (/\[\s*$/.test(b) && /^\s*\]/.test(after)) return true; // obj['key']
  const prop = b.match(/(?:^|[{,\s])(['"]?)([\w-]+)\1\s*:\s*$/);
  if (prop) return CODE_PROPS.has(prop[2]) || prop[2].startsWith('data-');
  const call = b.match(/\b([\w$]+)\s*(?:<[^()]*>)?\(\s*$/);
  if (call) return call[1] === 'h' || call[1] === 'svgEl' || CODE_CALLS.has(call[1]);
  // Further arguments of a code call: tauriInvoke('x', 'y'), classList.add('a', 'b').
  const later = b.match(/\b([\w$]+)\s*\([^()]*,\s*$/);
  if (later && CODE_CALLS.has(later[1]) && later[1] !== 'h') return true;
  if (/(\btype\s+\w+\s*=|(?<!\|)\|)\s*$/.test(b)) return true; // union types
  return false;
}

// The render measurement (docs/performance.md): developer output and a synthetic answer, in
// English only, never part of the interface.
const MEASUREMENT = new Set(['perf.ts', 'perf-corpus.ts']);
// GLSL and uniform names are never shown to the user.
const SHADERS = new Set(['orbgl.ts', 'backdropgl.ts']);
// Icon names and path data (ui/icons.ts, ui/icon-glyphs.ts), never shown as text.
const ICONS = new Set(['icons.ts', 'icon-glyphs.ts']);

/**
 * Every source file under the app page's folder `srcDir`, sub-folders included, relative to it,
 * then the quick-ask window's page. Tests are not the interface, and core/generated/ holds type
 * declarations made from the Rust types, except the settings schema (settings.ts), whose labels
 * and keywords are the settings dialog's text.
 */
export function sourceFiles(srcDir) {
  const generated = join(srcDir, 'core', 'generated');
  const files = readdirSync(srcDir, { recursive: true, withFileTypes: true })
    .filter((e) => e.isFile() && e.name.endsWith('.ts') && !e.name.endsWith('.test.ts') && !MEASUREMENT.has(e.name) && !ICONS.has(e.name) && !SHADERS.has(e.name))
    .filter((e) => e.parentPath !== generated || e.name === 'settings.ts')
    .map((e) => relative(srcDir, join(e.parentPath, e.name)))
    .sort();
  // The quick-ask window is a page of its own; it asks for the translations of its few strings.
  files.push(join('..', 'search.ts'));
  return files;
}

/** Interface text in a literal: what the catalog lists from it, `{n}` for each `${…}`. */
export function catalogText(lit) {
  if (isCode(lit)) return [];
  // Whole lines of text; whitespace at the ends is layout.
  return lit.text
    .split('\n')
    .map((part) => part.trim())
    .filter((t) => looksLikeText(t.replace(/\{\d+\}/g, 'X')));
}

/** A choice made on a count of one (`n === 1 ? 'tool' : 'tools'`): the English plural rule. */
const COUNT_CHOICE = /(?:[!=]==?|[<>]=?)\s*1\s*\?\s*(?:""\s*:\s*)?$/;
/** The quoted literals in a piece of code. */
const QUOTED = /(['"`])((?:\\.|(?!\1).)*)\1/g;
/** Words, as a sentence piece is made of: letters, spaces and light punctuation, two letters at least. */
const WORDS_ONLY = /^(?=.*\p{L}{2})[\p{L}\s'’,.;:!?()-]+$/u;

/**
 * The quoted literals of a conditional expression (`a ? 'x' : 'y'`), else none. A default for a
 * missing value (`a ?? 'none'`) is not a choice of words and does not count.
 */
function branches(expr) {
  if (!/(^|[^?])\?(?![?.])/.test(expr)) return [];
  return [...expr.matchAll(QUOTED)].map((m) => m[2]);
}

/**
 * Interface text built from pieces, which no translation can put back together in another
 * language's order or agreement. Each finding names its rule:
 *
 * - `plus`: a text literal joined with `+` or `+=` (`'Updated ' + time + ' ago'`).
 * - `suffix`: a template that ends a word with a conditional suffix (`tool${n === 1 ? '' : 's'}`).
 * - `count`: a text literal picked by comparing a count with 1 (`n === 1 ? 'tool' : 'tools'`);
 *   `plural()` picks the form by each language's rules instead.
 * - `piece`: a sentence template with a slot that picks between quoted words (`Delete ${n === 1 ?
 *   'this' : 'these'}`); write each whole sentence instead.
 * - `split`: a sentence cut across call arguments (`h('p', {}, 'Ready for a session in ', b, '?')`):
 *   an argument ending in a word and a space, or starting with a space and a lowercase word.
 *
 * A line may opt out with a comment `i18n-ok: <reason>` on it or on the line above; the reason
 * is required. Returns `{ line, rule, text }` for each finding.
 */
export function concatenations(src) {
  const found = [];
  const lines = src.split('\n');
  const lineOf = (at) => src.slice(0, at).split('\n').length;
  const allowed = (line) => [lines[line - 1], lines[line - 2]].some((l) => /i18n-ok:\s*\S/.test(l ?? ''));
  for (const lit of literals(src)) {
    const rule = ruleOf(lit);
    if (!rule) continue;
    const line = lineOf(lit.at);
    // One finding per rule and line: both branches of `n === 1 ? … : …` are one mistake.
    if (allowed(line) || found.some((f) => f.line === line && f.rule === rule)) continue;
    found.push({ line, rule, text: lit.text.trim() });
  }
  return found;
}

/** The rule a literal breaks, or null. */
function ruleOf(lit) {
  const b = lit.before.replace(/\s+/g, ' ');
  // A count's English word ("exchange") is not catalog text on its own, but is a plural all the same.
  const text = catalogText(lit).length > 0;
  if (COUNT_CHOICE.test(b) && !isCode(lit) && (text || WORDS_ONLY.test(lit.text.trim()))) return 'count';
  if (!text) return null;
  if (/(^|[^+])\+=? ?$/.test(b) || /^\s*\+(?!\+)/.test(lit.after)) return 'plus';
  if (lit.slots.some((slot, n) => new RegExp(`\\p{L}\\{${n}\\}`, 'u').test(lit.text) && branches(slot).some((q) => /^\p{L}{1,3}$/u.test(q)))) return 'suffix';
  const words = lit.text.replace(/\{\d+\}/g, ' ');
  const sentence = /\p{L}{2}/u.test(words) && /\s/.test(lit.text.trim());
  if (sentence && lit.slots.some((slot) => branches(slot).some((q) => WORDS_ONLY.test(q.trim())))) return 'piece';
  const argument = /[(,] ?$/.test(b) && /^\s*[,)]/.test(lit.after);
  if (argument && ((/\p{L} $/u.test(lit.text) && /^\s*,/.test(lit.after)) || (/^ \p{Ll}/u.test(lit.text) && /, ?$/.test(b)))) return 'split';
  return null;
}
