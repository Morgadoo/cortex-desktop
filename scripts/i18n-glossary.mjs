// The interface glossary's rule (src-tauri/i18n/glossary.json): one name per concept, so a
// forbidden word in an interface string is an error. Shared by check-i18n.mjs, which runs it on
// the real files, and its unit test (webview/pages/app/core/i18n-glossary.test.ts), which plants
// a forbidden word.

/** The languages the glossary rules, English first: its strings are the catalog itself. */
export const GLOSSARY_LANGUAGES = ['en', 'pt', 'es', 'fr', 'de', 'ar'];

/**
 * A forbidden entry as a regular expression. Whole words unless `word` is false; a letter or
 * digit next to the match makes it another word (`\b` does not know accented letters).
 */
export function forbiddenRegex(entry) {
  const body = entry.word === false ? `(?:${entry.pattern})` : `(?<![\\p{L}\\p{N}])(?:${entry.pattern})(?![\\p{L}\\p{N}])`;
  return new RegExp(body, entry.case ? 'u' : 'iu');
}

/**
 * The problems of the interface's strings against the glossary: one line per forbidden word
 * found, naming the language, the English key, the word and what to use instead.
 *
 * - `catalog`: the English strings (the keys);
 * - `translations`: language code → { English key: translated text };
 * - `skip`: English keys not checked (the settings' search keywords).
 */
export function glossaryProblems(glossary, { catalog, translations, skip = new Set() }) {
  const problems = [];
  const excepted = new Set();
  for (const e of glossary.exceptions ?? []) {
    if (!e.reason?.trim()) problems.push(`glossary.json: the exception for ${JSON.stringify(e.key)} has no reason`);
    for (const lang of e.langs ?? ['*']) excepted.add(`${lang}\u0000${e.key}`);
  }
  const isExcepted = (lang, key) => excepted.has(`${lang}\u0000${key}`) || excepted.has(`*\u0000${key}`);
  for (const lang of GLOSSARY_LANGUAGES) {
    const rules = (glossary.forbidden?.[lang] ?? []).map((entry) => ({ entry, re: forbiddenRegex(entry) }));
    const strings = lang === 'en' ? catalog.map((k) => [k, k]) : Object.entries(translations[lang] ?? {}).filter(([k]) => catalog.includes(k));
    for (const [key, text] of strings) {
      if (skip.has(key) || isExcepted(lang, key)) continue;
      for (const { entry, re } of rules) {
        const m = text.match(re);
        if (m) problems.push(`${lang}: ${JSON.stringify(key)} says “${m[0]}”; the glossary uses “${entry.use}” (${entry.concept})`);
      }
    }
  }
  return problems;
}

/** The settings' search keywords in the generated schema: synonyms on purpose, never checked. */
export function settingKeywords(generatedSettingsSource) {
  return new Set([...generatedSettingsSource.matchAll(/keywords:\s*"((?:[^"\\]|\\.)*)"/g)].map((m) => JSON.parse(`"${m[1]}"`)));
}

/** The words the settings search knows each group of Connections by (`GROUP_WORDS`): synonyms too. */
export function connectionWords(connectionsSource) {
  const groups = connectionsSource.match(/\bGROUP_WORDS\b[^=]*=\s*\{([\s\S]*?)\n\};/)?.[1] ?? '';
  return new Set([...groups.matchAll(/:\s*'([^']+)'/g)].map((m) => m[1]));
}
