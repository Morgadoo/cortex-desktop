#!/usr/bin/env node
//
// Build webview/ into src-tauri/dist/, where Tauri embeds the frontend:
//
//   webview/static/            →  dist/            pages, styles/ and images/, copied as they are
//   webview/styles/app/        →  dist/styles/app.css   the app's stylesheet, by interface folder, joined in order.txt's order
//   webview/pages/             →  dist/scripts/    window entries and local app chunks
//   node_modules (mermaid, marp) → dist/vendor/    one self-contained classic script each, for the diagram frame
//   node_modules (chart.js, d3, three) → dist/vendor/ the libraries mini apps may use, offline
//   pages/app/canvas/editor/     → dist/vendor/editor.js   Tiptap and the document editor, for the editor frame
//   node_modules (noVNC)         → dist/vendor/novnc.js    one ES module, for the agent's live screen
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
const vendorDir = join(outDir, 'vendor')

// "<source relative to webview/>": "<output name in dist/scripts/>", one bundle each.
// A listed source that is missing is a build failure.
// Each is loaded by one of the local pages in static/.
const entries = {
  'pages/app/shell/main.ts': 'app.js',
  'pages/search.ts': 'search.js',
  'pages/dictate.ts': 'dictate.js',
  'pages/record.ts': 'record.js',
  'pages/app-window.ts': 'app-window.js',
  'pages/theme.ts': 'theme.js',
}

// "<output name in dist/vendor/>": [the global the script sets, the source that exports it]. The
// diagram and editor frames (src-tauri/src/chat/toolkit/canvas/frames.rs) load these from
// `cortexapp://localhost/_vendor/<name>`, so diagrams, slides and the document editor work without
// Internet, and their code is fetched only when a frame needs it. The names must match LIBRARIES
// there. Classic scripts rather than ES modules: a module is fetched in CORS
// mode, which WebKitGTK refuses from the frame's opaque origin to the app's own scheme.
const vendorEntries = {
  'mermaid.js': ['cortexMermaid', "export { default as mermaid } from 'mermaid'; export { quoteLabels } from './webview/pages/app/canvas/mermaid-labels.ts'"],
  // `browser` applies Marp's WebKit polyfill (foreignObject slides do not scale there without it).
  'marp.js': ['cortexMarp', "export { Marp } from '@marp-team/marp-core'; export { browser } from '@marp-team/marp-core/browser'"],
  'editor.js': ['cortexEditor', "export { start } from './webview/pages/app/canvas/editor/frame.ts'"],
  // The libraries a mini app may load (`<script src="/_vendor/chart.js">`), so apps work offline and
  // never reach a CDN (network-egress-inventory). The third item sets the global each library's own
  // browser build sets, so code written for that build runs unchanged.
  'chart.js': ['cortexChart', "export { default as Chart } from 'chart.js/auto'", 'var Chart=cortexChart.Chart;'],
  'd3.js': ['cortexD3', "export * from 'd3'", 'var d3=cortexD3;'],
  // A plain object, because code written for the browser build adds its own parts to it.
  'three.js': ['cortexThree', "export * from 'three'", 'var THREE=Object.assign({},cortexThree);'],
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
for (const name of [...staticEntries, 'scripts', 'vendor']) {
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

// Count the whole startup graph: shared chunks are fetched with the entry module.
async function buildApp(source) {
  const { metafile } = await build({
    absWorkingDir: repoRoot,
    entryPoints: { app: source },
    outdir: scriptsDir,
    bundle: true,
    splitting: true,
    format: 'esm',
    target: 'es2020',
    metafile: true,
    logLevel: 'warning',
    chunkNames: 'chunks/[name]-[hash]',
  })
  const outputs = metafile.outputs
  const entry = Object.keys(outputs).find((path) => resolve(repoRoot, path) === join(scriptsDir, 'app.js'))
  const initial = new Set()
  function visit(path) {
    if (initial.has(path)) return
    initial.add(path)
    for (const dep of outputs[path].imports) if (dep.kind !== 'dynamic-import') visit(dep.path)
  }
  for (const output of Object.values(outputs)) {
    for (const dep of output.imports) {
      if (dep.external || !outputs[dep.path] || !isFile(resolve(repoRoot, dep.path))) fail(`unpackaged module: ${dep.path}`)
    }
  }
  visit(entry)
  const inputs = new Set([...initial].flatMap((path) => Object.keys(outputs[path].inputs)))
  for (const page of ['settings/dialog', 'pages/agents', 'pages/activity-page', 'pages/packages', 'pages/project-home', 'pages/library', 'pages/notes-editor', 'canvas/gallery']) {
    const input = `webview/pages/app/${page}.ts`
    if (!metafile.inputs[input] || inputs.has(input)) fail(`expected lazy module: ${input}`)
  }
  const bytes = [...initial].reduce((sum, path) => sum + outputs[path].bytes, 0)
  console.log(`build-webview: app.js ${outputs[entry].bytes} B; initial ${bytes} B in ${initial.size} modules`)
}

try {
  await Promise.all(
    pairs.map(([sourceRel, outName]) =>
      outName === 'app.js'
        ? buildApp(join(srcDir, sourceRel))
        : build({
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

// The vendor bundles: one file each, with every dynamic import inlined (no splitting), because
// the frame can load only the exact names the app serves.
try {
  await Promise.all(
    Object.entries(vendorEntries).map(([outName, [globalName, contents, footer]]) =>
      build({
        stdin: { contents, resolveDir: repoRoot, loader: 'js' },
        outfile: join(vendorDir, outName),
        bundle: true,
        splitting: false,
        format: 'iife',
        globalName,
        platform: 'browser',
        target: 'es2020',
        minify: true,
        legalComments: 'eof',
        logLevel: 'warning',
        ...(footer ? { footer: { js: footer } } : {}),
      })
    )
  )
} catch {
  fail('esbuild failed on the vendor bundles')
}
// A bundle that still loads code from a URL would fail offline, which is what they are for. CSS
// `@import`s of web fonts in Marp's themes are not code: the frame's policy blocks them and the
// slides fall back to local fonts.
for (const name of Object.keys(vendorEntries)) {
  const path = join(vendorDir, name)
  if (!isFile(path)) fail(`vendor bundle not written at ${path}`)
  const code = readFileSync(path, 'utf8')
  // The app checks a served bundle starts like this (Tauri answers a missing file with index.html).
  if (!code.startsWith(`var ${vendorEntries[name][0]}=`)) fail(`${name} does not start by setting ${vendorEntries[name][0]}`)
  if (/(?<!@)\bimport\s*\(?\s*["'`]https?:|\bfrom\s*["'`]https?:/.test(code)) fail(`${name} imports from the network`)
  console.log(`build-webview: vendor/${name} ${(statSync(path).size / 1024).toFixed(0)} KiB`)
}

// noVNC, for the agent's live screen (R6.5). Its browser checks use a top-level `await`, which an
// IIFE cannot hold, so it is one ES module that the app's own window imports from its own origin
// when a panel first opens (never from a frame, so the CORS note above does not apply).
const novnc = join(vendorDir, 'novnc.js')
try {
  await build({
    stdin: { contents: "export { default as RFB } from '@novnc/novnc'", resolveDir: repoRoot, loader: 'js' },
    outfile: novnc,
    bundle: true,
    format: 'esm',
    platform: 'browser',
    target: 'es2022',
    minify: true,
    legalComments: 'eof',
    logLevel: 'warning',
  })
} catch {
  fail('esbuild failed on the noVNC bundle')
}
if (/(?<!@)\bimport\s*\(?\s*["'`]https?:|\bfrom\s*["'`]https?:/.test(readFileSync(novnc, 'utf8'))) fail('novnc.js imports from the network')
console.log(`build-webview: vendor/novnc.js ${(statSync(novnc).size / 1024).toFixed(0)} KiB`)

console.log(`build-webview: copied ${staticEntries.length} static entr${staticEntries.length === 1 ? 'y' : 'ies'} and wrote ${pairs.length} bundle(s) to ${outDir}`)
