#!/usr/bin/env node
//
// Collects the interface's English strings from the app page's source (and the quick-ask window's,
// the Ligações catalog's names, descriptions and categories, and the backend's `ui_text("…")`
// text, which it writes in the interface's language with no window there) into
// src-tauri/i18n/catalog.json: the list the interface translations cover. Template literals
// become `{0}`, `{1}`… in place of what they insert. Only the app's own text is listed, so the
// page translates only text from this catalog and never what users wrote.
//
//   node scripts/ui-strings.mjs           writes the catalog
//   node scripts/ui-strings.mjs --check   fails when the catalog is out of date

import { readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { catalogText, literals, sourceFiles } from './i18n-source.mjs'

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const srcDir = join(root, 'webview', 'pages', 'app')
const out = join(root, 'src-tauri', 'i18n', 'catalog.json')

const strings = new Set()
for (const file of sourceFiles(srcDir)) {
  for (const lit of literals(readFileSync(join(srcDir, file), 'utf8'))) for (const t of catalogText(lit)) strings.add(t)
}

// The Ligações catalog is data the page shows: its entries' names and descriptions, and the
// category labels from the module that reads it.
const shared = join(root, 'webview', 'shared')
const catalog = JSON.parse(readFileSync(join(shared, 'connector-catalog.json'), 'utf8'))
for (const entry of Object.values(catalog).flat()) for (const t of [entry.name, entry.description]) if (t) strings.add(t)
for (const lit of literals(readFileSync(join(shared, 'connector-catalog.ts'), 'utf8'))) for (const t of catalogText(lit)) strings.add(t)

// Text the backend writes for the person on its own, such as an agent run's report: each
// `ui_text("…")` call's literal (chat/ui/ui_language.rs, `shown_text`).
const backend = join(root, 'src-tauri', 'src')
for (const file of readdirSync(backend, { recursive: true })) {
  if (!String(file).endsWith('.rs')) continue
  for (const m of readFileSync(join(backend, String(file)), 'utf8').matchAll(/\bui_text\(\s*"((?:[^"\\]|\\.)*)"\s*\)/g)) strings.add(JSON.parse(`"${m[1]}"`))
}

// The built-in models' notes (local_models/catalog.rs), which Settings → Model and the welcome
// show under each model: the `note: "…"` fields and the strings of the notes' constants.
const models = ['catalog.rs', 'catalog/speech_models.rs'].map((file) => readFileSync(join(backend, 'chat', 'models', 'local_models', file), 'utf8')).join('\n')
for (const m of models.matchAll(/\bnote:\s*"((?:[^"\\]|\\.)*)"|const [A-Z_]+_NOTE: &str =\s*"((?:[^"\\]|\\.)*)"/g)) strings.add(JSON.parse(`"${m[1] ?? m[2]}"`))

const list = [...strings].sort((a, b) => a.localeCompare(b))
const json = `${JSON.stringify(list, null, 1)}\n`
if (process.argv.includes('--check')) {
  if (readFileSync(out, 'utf8') !== json) {
    console.error('ui-strings: src-tauri/i18n/catalog.json is out of date; run node scripts/ui-strings.mjs')
    process.exit(1)
  }
} else {
  writeFileSync(out, json)
  console.log(`ui-strings: ${list.length} strings`)
}
