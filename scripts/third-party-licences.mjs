#!/usr/bin/env node
/**
 * Writes one readable file with every library in the Linux packages: name, version, licence and text, each
 * different text once. Builds nothing; it needs `npm ci` done and fetches the locked crates.
 *
 *   node scripts/third-party-licences.mjs src-tauri/third-party-licences.txt
 *
 * In the app are the crates that Cargo links for Linux (no build, test or macro crates), those of the
 * embedded script interpreter, and the npm packages that package-lock.json does not mark as `dev`, but for
 * those with types alone. `licences/list.json` has what no lock file names, and the exceptions: a library
 * that brings no text stops this unless it is there, with the reason and a text of `licences/`.
 */
import { execFileSync } from 'node:child_process';
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const NAME = /^(un)?licen[cs]e|^copying|^copyright|^notice|third.?party.*(licen|notice)/i;
const CODE = /\.(rs|[cm]?[jt]s|json|html|c|h|cpp|py|go|toml|ya?ml|sh|cmake)$/i;
const ASIDE = /(^|\/)(node_modules|tests?|examples|benches|resources|assets)\//;

const files = (dir) =>
  readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => relative(dir, join(entry.parentPath, entry.name)));

/** The licence files of a package, those of code it carries from others included. */
export const textsOf = (dir) =>
  files(dir)
    .filter((file) => (NAME.test(basename(file)) || /^licen[cs]es$/i.test(basename(dirname(file)))) && !CODE.test(file) && !ASIDE.test(file))
    .sort()
    .map((file) => readFileSync(join(dir, file), 'utf8'));

/** The npm packages of a lock file that are in the app. */
export const npmPackages = (lock, at) =>
  Object.entries(lock.packages)
    .filter(([path, entry]) => path && !entry.dev && !entry.devOptional && !entry.link)
    .map(([path, entry]) => ({ name: path.split('node_modules/').pop(), version: entry.version, licence: entry.license, dir: join(at, path) }))
    .filter(({ dir }) => files(dir).some((file) => /\.([cm]?js|css)$/.test(file) && !ASIDE.test(file)));

/** The crates that are linked into `name` for `target`. */
function crates(manifest, name, target) {
  const cargo = (...args) => execFileSync('cargo', [...args, '--locked', '--manifest-path', manifest], { cwd: join(root, 'src-tauri'), encoding: 'utf8', maxBuffer: 2 ** 28 });
  cargo('fetch', '--target', target);
  const linked = new Set(cargo('tree', '-p', name, '-e', 'normal,no-proc-macro', '--target', target, '--prefix', 'none', '-f', '{p}').match(/^\S+ v\S+/gm));
  return JSON.parse(cargo('metadata', '--format-version', '1', '--filter-platform', target))
    .packages.filter((found) => found.source && linked.has(`${found.name} v${found.version}`))
    .map((found) => ({ name: found.name, version: found.version, licence: found.license, dir: dirname(found.manifest_path) }));
}

/** The file's text. `extras` are libraries with their `texts` already; `own` gives a text of `licences/`. */
export function document(libraries, extras, exceptions, own) {
  const missing = [];
  const texts = new Map();
  const all = new Map(libraries.map((library) => [`${library.name} ${library.version}`, library]));
  const lines = [...all.values(), ...extras]
    .sort((a, b) => a.name.localeCompare(b.name, 'en') || a.version.localeCompare(b.version, 'en'))
    .map(({ name, version, licence, dir, texts: given }) => {
      const label = `${name} ${version}`;
      const exception = exceptions[name]?.declares === (licence ?? null) ? exceptions[name] : undefined;
      // A few lines that only point at another file are not a licence.
      const found = [...(given ?? exception?.texts ?? []).map(own), ...(dir ? textsOf(dir) : [])];
      const shown = licence ?? exception?.licence;
      if (!shown || !found.some((text) => text.length > 400)) missing.push(`${label} (${licence ?? 'no licence declared'})`);
      const numbers = found.map((text) => {
        const key = text.replace(/\s+/g, ' ').trim();
        if (!texts.has(key)) texts.set(key, { number: texts.size + 1, text: text.trim(), users: new Set() });
        return texts.get(key).users.add(label) && texts.get(key).number;
      });
      return `${label} | ${shown} | ${[...new Set(numbers)].join(', ')}`;
    });
  if (missing.length) throw new Error(`no licence text, and no exception in scripts/licences/list.json: ${missing.join('; ')}`);
  const bodies = [...texts.values()].map(({ number, text, users }) => `${'='.repeat(80)}\nText ${number}, of: ${[...users].join(', ')}\n\n${text}\n`);
  return `The libraries in Cortex, each under its own licence. Cortex itself is under the GPL-3.0.\n\nName and version | licence | its texts below\n\n${lines.join('\n')}\n\n${bodies.join('\n')}`;
}

if (import.meta.main) {
  const read = (file) => JSON.parse(readFileSync(join(root, file), 'utf8'));
  const { exceptions, extras, versions } = read('scripts/licences/list.json');
  const app = crates(join(root, 'src-tauri/Cargo.toml'), 'cortex', 'x86_64-unknown-linux-gnu');
  const script = crates(join(root, 'src-tauri/crates/cortex-sandbox/wasm/js-runtime/Cargo.toml'), 'js-runtime', 'wasm32-wasip2');
  const now = {
    'sherpa-onnx': app.find(({ name }) => name === 'sherpa-onnx-sys')?.version,
    'llama.cpp': read('src-tauri/src/chat/models/local_models/llama-release.json').tag,
    Rust: /channel = "(.*)"/.exec(readFileSync(join(root, 'src-tauri/rust-toolchain.toml'), 'utf8'))[1],
    'Rust of js-runtime.wasm': /^RUST=(.*)$/m.exec(readFileSync(join(root, 'scripts/build-js-runtime.sh'), 'utf8'))[1],
  };
  for (const [name, version] of Object.entries(versions)) if (now[name] !== version) throw new Error(`${name} is now ${now[name]}: see what it contains and update scripts/licences/list.json`);
  const libraries = [...app, ...script, ...npmPackages(read('package-lock.json'), root)];
  const text = document(libraries, extras, exceptions, (name) => readFileSync(join(root, 'scripts/licences', `${name}.txt`), 'utf8'));
  writeFileSync(process.argv[2], text);
  console.log(`third-party-licences: ${text.match(/^.+ \| .+ \| [\d, ]+$/gm).length} libraries, ${Math.round(text.length / 1024)} KB`);
}
