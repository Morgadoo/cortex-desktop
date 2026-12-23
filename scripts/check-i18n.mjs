#!/usr/bin/env node
//
// Checks the interface's text for translation:
//
// - the string catalog (src-tauri/i18n/catalog.json) is current with the page's source;
// - no interface text is built from pieces (`concatenations` in i18n-source.mjs says which
//   patterns, and how a line opts out with `i18n-ok: <reason>`);
// - each bundled language translates every plural pair (`{ one: '…', other: '…' }` in the
//   source) with a plural expression that has all the forms the language needs, and every
//   plural expression in a translation file parses;
// - no interface string uses a word the glossary forbids (src-tauri/i18n/glossary.json, one name
//   per concept; the rule is in i18n-glossary.mjs);
// - the search words of every setting and connection group are translated in each language.
//
// The matcher that applies translations is unit-tested in webview/pages/app/core/i18n.test.ts
// (`npm test`).
//
//   node scripts/check-i18n.mjs

import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { buildSync } from 'esbuild'
import { concatenations, sourceFiles } from './i18n-source.mjs'
import { connectionWords, glossaryProblems, settingKeywords } from './i18n-glossary.mjs'

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const srcDir = join(root, 'webview', 'pages', 'app')
const LANGUAGES = ['pt', 'es', 'fr', 'de', 'ar']

execFileSync(process.execPath, [join(root, 'scripts', 'ui-strings.mjs'), '--check'], { stdio: 'inherit' })

// The page's own plural reader, so the check and the page agree on what a plural expression is.
const pluralJs = buildSync({ entryPoints: [join(srcDir, 'core', 'plural.ts')], bundle: true, write: false, format: 'esm' }).outputFiles[0].text
const { parsePlural, pluralCategoriesOf } = await import(`data:text/javascript;base64,${Buffer.from(pluralJs).toString('base64')}`)

const problems = []

const sources = sourceFiles(srcDir).map((file) => ({ file, src: readFileSync(join(srcDir, file), 'utf8') }))
for (const { file, src } of sources) {
  for (const f of concatenations(src)) {
    problems.push(`webview/pages/app/${file}:${f.line}: ${f.rule}: ${JSON.stringify(f.text.slice(0, 80))} is built from pieces; write the whole sentence with {0} slots, or plural() for a count`)
  }
}

// Plural pairs as the source writes them: `{ one: '…', other: '…' }`.
const PAIR = /\{\s*one:\s*(['"`])((?:\\.|(?!\1).)*)\1\s*,\s*other:\s*(['"`])((?:\\.|(?!\3).)*)\3\s*,?\s*\}/g
const unquote = (s) => s.replace(/\\(.)/g, '$1')
const pairs = new Map()
for (const { file, src } of sources) for (const m of src.matchAll(PAIR)) pairs.set(`${unquote(m[2])}\u0000${unquote(m[4])}`, file)

for (const code of LANGUAGES) {
  const map = JSON.parse(readFileSync(join(root, 'src-tauri', 'i18n', `${code}.json`), 'utf8'))
  const needed = pluralCategoriesOf(code)
  // Why `value` is not a complete plural expression for this language, or null when it is.
  const incomplete = (value) => {
    const parsed = parsePlural(value)
    if (!parsed) return 'is not a plural expression'
    const missing = needed.filter((c) => parsed.branches[c] === undefined)
    return missing.length ? `lacks the form(s) ${missing.join(', ')}` : null
  }
  for (const [en, value] of Object.entries(map)) {
    if (/^\s*\{\d+\s*,\s*plural\b/.test(value) && !parsePlural(value)) problems.push(`${code}.json: the plural expression for ${JSON.stringify(en)} does not parse`)
  }
  for (const [key, file] of pairs) {
    const [one, other] = key.split('\u0000')
    if (code === LANGUAGES[0] && !other.includes('{0}')) problems.push(`${file}: the plural sentence ${JSON.stringify(other)} has no {0} for its count`)
    if (map[other] === undefined) problems.push(`${code}.json: no translation of ${JSON.stringify(other)} (plural pair in ${file})`)
    else {
      const why = incomplete(map[other])
      if (why) problems.push(`${code}.json: the translation of ${JSON.stringify(other)} ${why} (plural pair in ${file}; ${code} needs ${needed.join(', ')})`)
    }
    // The "one" sentence is only ever shown for 1: a plain translation will do, or a complete expression.
    if (map[one] === undefined) problems.push(`${code}.json: no translation of ${JSON.stringify(one)} (plural pair in ${file})`)
    else if (parsePlural(map[one]) && incomplete(map[one])) problems.push(`${code}.json: the translation of ${JSON.stringify(one)} ${incomplete(map[one])}`)
  }
}

// What the settings search knows each setting and each group of Connections by.
const searchWords = new Set([
  ...settingKeywords(readFileSync(join(srcDir, 'core', 'generated', 'settings.ts'), 'utf8')),
  ...connectionWords(readFileSync(join(srcDir, 'core', 'connections.ts'), 'utf8')),
])

// One name per concept: the glossary's forbidden words, in English (the catalog) and each language.
{
  const glossary = JSON.parse(readFileSync(join(root, 'src-tauri', 'i18n', 'glossary.json'), 'utf8'))
  const catalog = JSON.parse(readFileSync(join(root, 'src-tauri', 'i18n', 'catalog.json'), 'utf8'))
  const translations = Object.fromEntries(LANGUAGES.map((code) => [code, JSON.parse(readFileSync(join(root, 'src-tauri', 'i18n', `${code}.json`), 'utf8'))]))
  for (const p of glossaryProblems(glossary, { catalog, translations, skip: searchWords })) problems.push(`glossary: ${p}`)
}

// Words without a translation are found only by somebody who types English.
if (searchWords.size < 50) problems.push(`only ${searchWords.size} search words were read: the sources changed shape`)
for (const code of LANGUAGES) {
  const map = JSON.parse(readFileSync(join(root, 'src-tauri', 'i18n', `${code}.json`), 'utf8'))
  for (const words of searchWords) if (!map[words]) problems.push(`${code}.json: no translation of the search words ${JSON.stringify(words)}`)
}

if (problems.length) {
  for (const p of problems) console.error(`check-i18n: ${p}`)
  console.error(`check-i18n: ${problems.length} problem(s)`)
  process.exit(1)
}
console.log('check-i18n: ok')
