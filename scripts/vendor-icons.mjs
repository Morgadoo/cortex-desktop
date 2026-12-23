#!/usr/bin/env node
//
// Copy the interface's icons out of Phosphor (MIT, devDependency @phosphor-icons/core, pinned)
// into webview/pages/app/ui/icon-glyphs.ts, so the app carries only the ~100 glyphs it draws and
// needs no icon package at run time.
//
//   node scripts/vendor-icons.mjs           write icon-glyphs.ts
//   node scripts/vendor-icons.mjs --check   fail if icon-glyphs.ts is not what this script writes
//
// To add an icon: add a line to GLYPHS (our name → Phosphor's name, https://phosphoricons.com),
// and to FILLED if it can be shown active, then run the script. Our names stay stable when the
// drawing changes, so callers never name Phosphor's icons.

import { spawnSync } from 'node:child_process'
import { readFileSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const repoRoot = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const pkgDir = join(repoRoot, 'node_modules', '@phosphor-icons', 'core')
const outFile = join(repoRoot, 'webview', 'pages', 'app', 'ui', 'icon-glyphs.ts')

/** Our icon name → Phosphor's icon name. */
const GLYPHS = {
  apps: 'app-window',
  archive: 'archive',
  arrowDown: 'arrow-down',
  back: 'caret-left',
  bell: 'bell',
  bolt: 'lightning',
  book: 'book-open',
  bookmark: 'bookmark-simple',
  brain: 'brain',
  branch: 'git-branch',
  calendar: 'calendar-blank',
  chart: 'chart-bar',
  chat: 'chat-circle',
  // A chat that is not kept: Phosphor has no dashed bubble; the ghost is the usual "leaves no trace".
  chatDashed: 'ghost',
  check: 'check',
  checkCircle: 'check-circle',
  checklist: 'list-checks',
  chevron: 'caret-down',
  chevronLeft: 'caret-left',
  chevronRight: 'caret-right',
  chevronUp: 'caret-up',
  clock: 'clock',
  close: 'x',
  code: 'code',
  columnAdd: 'columns-plus-right',
  columns: 'columns',
  context: 'chart-pie-slice',
  copy: 'copy',
  discord: 'discord-logo',
  dot: 'dot-outline',
  download: 'download-simple',
  edit: 'note-pencil',
  expand: 'arrows-out-simple',
  eye: 'eye',
  file: 'file',
  files: 'files',
  folder: 'folder',
  forward: 'caret-right',
  globe: 'globe',
  grid: 'squares-four',
  hand: 'hand',
  image: 'image',
  info: 'info',
  key: 'key',
  library: 'books',
  link: 'link-simple',
  list: 'list-bullets',
  listOrdered: 'list-numbers',
  menu: 'list',
  mic: 'microphone',
  monitor: 'monitor',
  moon: 'moon',
  more: 'dots-three',
  outputs: 'package',
  palette: 'palette',
  pause: 'pause',
  pencil: 'pencil-simple',
  pin: 'push-pin',
  play: 'play',
  plug: 'plug',
  plus: 'plus',
  quote: 'quotes',
  react: 'atom',
  redo: 'arrow-u-up-right',
  reset: 'arrow-counter-clockwise',
  retry: 'arrow-clockwise',
  rowAdd: 'rows-plus-bottom',
  rule: 'minus',
  search: 'magnifying-glass',
  send: 'arrow-up',
  settings: 'gear',
  share: 'share-network',
  shield: 'shield',
  sidebar: 'sidebar-simple',
  skill: 'flask',
  slack: 'slack-logo',
  sparkle: 'sparkle',
  speaker: 'speaker-high',
  spinner: 'circle-notch',
  star: 'star',
  stop: 'stop',
  sun: 'sun',
  table: 'table',
  tag: 'tag',
  telegram: 'telegram-logo',
  terminal: 'terminal-window',
  thumbDown: 'thumbs-down',
  thumbUp: 'thumbs-up',
  timer: 'timer',
  tool: 'wrench',
  trash: 'trash',
  trend: 'trend-up',
  undo: 'arrow-u-up-left',
  upload: 'upload-simple',
  user: 'user',
  video: 'video-camera',
  wait: 'hourglass-medium',
  wave: 'waveform',
  workflow: 'flow-arrow',
}

/**
 * Removing a row or a column: Phosphor draws adding one (rows-plus-bottom, columns-plus-right)
 * but not removing it. These are the same drawings with the plus's upright taken out.
 */
const DERIVED = {
  rowDelete: { from: 'rows-plus-bottom', plus: 'M160,216a8,8,0,0,1-8,8H136v16a8,8,0,0,1-16,0V224H104a8,8,0,0,1,0-16h16V192a8,8,0,0,1,16,0v16h16A8,8,0,0,1,160,216Z', minus: 'M160,216a8,8,0,0,1-8,8H104a8,8,0,0,1,0-16h48A8,8,0,0,1,160,216Z' },
  columnDelete: {
    from: 'columns-plus-right',
    plus: 'm96-80a8,8,0,0,1-8,8H224v16a8,8,0,0,1-16,0V136H192a8,8,0,0,1,0-16h16V104a8,8,0,0,1,16,0v16h16A8,8,0,0,1,248,128Z',
    minus: 'm96-80a8,8,0,0,1-8,8H192a8,8,0,0,1,0-16h48A8,8,0,0,1,248,128Z',
  },
}

/** Icons that also come in Phosphor's fill weight, for the selected place or a pressed button. */
const FILLED = [
  'bell',
  'bolt',
  'bookmark',
  'chat',
  'checklist',
  'clock',
  'code',
  'download',
  'eye',
  'folder',
  'library',
  'palette',
  'pin',
  'plug',
  'search',
  'settings',
  'shield',
  'sparkle',
  'star',
  'thumbDown',
  'thumbUp',
  'tool',
  'user',
  'workflow',
]

function paths(weight, name) {
  const file = join(pkgDir, 'assets', weight, `${name}${weight === 'regular' ? '' : `-${weight}`}.svg`)
  const svg = readFileSync(file, 'utf8')
  const ds = [...svg.matchAll(/<path d="([^"]+)"/g)].map((m) => m[1])
  if (ds.length === 0 || /<(?!path|svg|\/)/.test(svg)) throw new Error(`vendor-icons: ${file} is not a plain path icon`)
  return ds
}

function entry(name, ds) {
  return `  ${name}: ${ds.length === 1 ? `'${ds[0]}'` : `[${ds.map((d) => `'${d}'`).join(', ')}]`},`
}

/** The file as Biome formats it, so `npm run lint` and `--check` agree. */
function format(source) {
  const run = spawnSync(join(repoRoot, 'node_modules', '.bin', 'biome'), ['format', `--stdin-file-path=${outFile}`], { input: source, encoding: 'utf8' })
  if (run.status !== 0) throw new Error(`vendor-icons: biome format failed: ${run.stderr}`)
  return run.stdout
}

const version = JSON.parse(readFileSync(join(pkgDir, 'package.json'), 'utf8')).version
const regular = {}
for (const [ours, theirs] of Object.entries(GLYPHS)) regular[ours] = paths('regular', theirs)
for (const [ours, { from, plus, minus }] of Object.entries(DERIVED)) {
  const [d] = paths('regular', from)
  if (!d.includes(plus)) throw new Error(`vendor-icons: ${from} changed; update DERIVED.${ours}`)
  regular[ours] = [d.replace(plus, minus)]
}
const names = Object.keys(regular).sort()
const filled = [...FILLED].sort()
for (const name of filled) if (!GLYPHS[name]) throw new Error(`vendor-icons: FILLED names ${name}, which is not in GLYPHS`)

const out = format(`/**
 * The interface's icons: Phosphor Icons ${version} (MIT, https://phosphoricons.com), the regular
 * weight on a 256-unit grid and the fill weight for active states. See THIRD-PARTY-NOTICES.md.
 *
 * Generated by scripts/vendor-icons.mjs from @phosphor-icons/core; do not edit by hand. Our
 * names map to Phosphor's there.
 */

/** A glyph: one path, or several drawn together. */
export type Glyph = string | readonly string[];

export const REGULAR = {
${names.map((n) => entry(n, regular[n])).join('\n')}
} as const satisfies Record<string, Glyph>;

export type IconName = keyof typeof REGULAR;

export const FILL: Partial<Record<IconName, Glyph>> = {
${filled.map((n) => entry(n, paths('fill', GLYPHS[n]))).join('\n')}
};
`)

if (process.argv.includes('--check')) {
  let now = ''
  try {
    now = readFileSync(outFile, 'utf8')
  } catch {}
  if (now !== out) {
    console.error('vendor-icons: webview/pages/app/ui/icon-glyphs.ts is out of date; run node scripts/vendor-icons.mjs')
    process.exit(1)
  }
} else {
  writeFileSync(outFile, out)
  console.log(`vendor-icons: ${names.length} icons, ${filled.length} filled, from Phosphor ${version}`)
}
