#!/usr/bin/env node
//
// Regenerate every raster icon from the SVG sources in src-tauri/icons/:
//   icon.svg       → the bundle icons (PNG sizes, Windows .ico, macOS .icns, Store logos)
//                    and the browser extension's icon32.png / icon128.png
//   tray-icon.svg  → tray-icon-light.png (black) and tray-icon-dark.png (white)
// `tauri icon` rasterises SVG itself, so this needs nothing beyond the npm dependencies.

import { copyFileSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { spawnSync } from 'node:child_process'

const repoRoot = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const iconsDir = join(repoRoot, 'src-tauri', 'icons')
const extensionDir = join(repoRoot, 'extension')
const scratch = mkdtempSync(join(tmpdir(), 'cortex-icons-'))
let renders = 0

function tauriIcon(args) {
  const run = spawnSync('npx', ['tauri', 'icon', ...args], { cwd: repoRoot, stdio: 'inherit', env: process.env })
  if (run.status !== 0) {
    rmSync(scratch, { recursive: true, force: true })
    console.error('build-desktop-icons: tauri icon failed')
    process.exit(1)
  }
}

/** Renders `svg` at `size` pixels into `dest`. */
function render(svg, size, dest) {
  const out = join(scratch, String(renders++))
  tauriIcon([svg, '-p', String(size), '-o', out])
  copyFileSync(join(out, `${size}x${size}.png`), dest)
}

const appSvg = join(iconsDir, 'icon.svg')
tauriIcon([appSvg, '-o', iconsDir])
for (const sub of ['android', 'ios']) {
  rmSync(join(iconsDir, sub), { recursive: true, force: true })
}

render(appSvg, 32, join(extensionDir, 'icon32.png'))
render(appSvg, 128, join(extensionDir, 'icon128.png'))

const traySvg = join(iconsDir, 'tray-icon.svg')
render(traySvg, 192, join(iconsDir, 'tray-icon-light.png'))
const whiteTray = join(scratch, 'tray-icon-white.svg')
writeFileSync(whiteTray, readFileSync(traySvg, 'utf8').replaceAll('#000000', '#FFFFFF'))
render(whiteTray, 192, join(iconsDir, 'tray-icon-dark.png'))

rmSync(scratch, { recursive: true, force: true })
console.log('build-desktop-icons: regenerated the app, tray and extension icons')
