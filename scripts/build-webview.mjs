#!/usr/bin/env node
//
// Build webview/ into src-tauri/dist/, where Tauri embeds the frontend:
//
//   webview/static/            →  dist/            pages, styles/ and images/, copied as they are
//   webview/styles/app/        →  dist/styles/app.css   the app's stylesheet, by interface folder, joined in order.txt's order
//   webview/pages/             →  dist/scripts/    one bundle per entry below
//
// dist/ is gitignored and rebuilt every run, so it cannot drift from its sources. Only the
// folders this script owns are cleared.
//
// Types are not checked here: esbuild erases them. `npm run typecheck` is the gate.
//
// Node rather than shell so the Windows CI runner can execute it: npm runs scripts
// through cmd.exe there, which cannot invoke a .sh file.

import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { build } from 'esbuild'

const repoRoot = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const srcDir = join(repoRoot, 'webview')
const staticDir = join(srcDir, 'static')
const outDir = join(repoRoot, 'src-tauri', 'dist')
const scriptsDir = join(outDir, 'scripts')

// "<source relative to webview/>": "<output name in dist/scripts/>", one bundle each.
// A listed source that is missing is a build failure.
// Each is loaded by one of the local pages in static/.
const entries = {
  'pages/app/shell/main.ts': 'app.js',
  'pages/search.ts': 'search.js',
  'pages/dictate.ts': 'dictate.js',
  'pages/record.ts': 'record.js',
  'pages/theme.ts': 'theme.js',
}

function fail(message) {
  console.error(`build-webview: ${message}`)
  process.exit(1)
}

const isDirectory = (path) => existsSync(path) && statSync(path).isDirectory()
const isFile = (path) => existsSync(path) && statSync(path).isFile()

if (!isDirectory(srcDir)) fail(`source directory not found at ${srcDir}`)
if (!isDirectory(staticDir)) fail(`static directory not found at ${staticDir}`)

const pairs = Object.entries(entries)
for (const [sourceRel] of pairs) {
  const sourcePath = join(srcDir, sourceRel)
  if (!isFile(sourcePath)) fail(`entry source not found at ${sourcePath}`)
}

mkdirSync(outDir, { recursive: true })
const staticEntries = readdirSync(staticDir).filter((name) => name !== '.DS_Store')
for (const name of [...staticEntries, 'scripts']) {
  rmSync(join(outDir, name), { recursive: true, force: true })
}
for (const name of staticEntries) {
  cpSync(join(staticDir, name), join(outDir, name), {
    recursive: true,
    filter: (path) => !path.endsWith('.DS_Store'),
  })
}

// The app's stylesheet: one folder per interface area under webview/styles/app/, joined in the
// order order.txt lists into dist/styles/app.css. The order is the cascade's: of two equally
// specific rules the later one wins. A stylesheet the list leaves out is a build failure.
const appStylesDir = join(srcDir, 'styles', 'app')
const appStyles = readFileSync(join(appStylesDir, 'order.txt'), 'utf8')
  .split('\n')
  .map((line) => line.trim())
  .filter((line) => line && !line.startsWith('#'))
const present = readdirSync(appStylesDir, { recursive: true })
  .map((file) => String(file).split('\\').join('/'))
  .filter((file) => file.endsWith('.css'))
const unlisted = present.filter((file) => !appStyles.includes(file))
if (unlisted.length) fail(`${unlisted.join(', ')} in webview/styles/app/ is not listed in order.txt`)
writeFileSync(
  join(outDir, 'styles', 'app.css'),
  appStyles
    .map((file) => {
      const path = join(appStylesDir, file)
      if (!isFile(path)) fail(`app stylesheet not found at ${path}`)
      return readFileSync(path, 'utf8')
    })
    .join('')
)

try {
  await Promise.all(
    pairs.map(([sourceRel, outName]) =>
      build({
        entryPoints: [join(srcDir, sourceRel)],
        outfile: join(scriptsDir, outName),
        bundle: true,
        format: 'iife',
        target: 'es2020',
        logLevel: 'warning',
      })
    )
  )
} catch {
  fail('esbuild failed')
}

console.log(`build-webview: copied ${staticEntries.length} static entr${staticEntries.length === 1 ? 'y' : 'ies'} and wrote ${pairs.length} bundle(s) to ${outDir}`)
