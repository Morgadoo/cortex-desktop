/** The list of licences, on made-up libraries, and that the packages carry it. */
import assert from 'node:assert/strict';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { after, test } from 'node:test';
import { document, npmPackages } from './third-party-licences.mjs';

const home = mkdtempSync(join(tmpdir(), 'licences-'));
after(() => rmSync(home, { recursive: true, force: true }));

const LONG = `Permission is hereby granted ${'made-up words '.repeat(40)}`;
const put = (path, text) => {
  mkdirSync(dirname(join(home, path)), { recursive: true });
  writeFileSync(join(home, path), text);
};
const library = (name, licence, files = {}) => {
  put(`${name}/index.js`, '');
  for (const [file, text] of Object.entries(files)) put(`${name}/${file}`, text);
  return { name, version: '1.0.0', licence, dir: join(home, name) };
};
const own = (name) => `${name}: ${LONG}`;

test('a library with no text, or only a pointer to one, stops it and is named', () => {
  const good = library('good', 'MIT', { LICENSE: LONG });
  assert.throws(() => document([good, library('bare', 'MIT')], [], {}, own), /bare 1\.0\.0 \(MIT\)/);
  assert.throws(() => document([good, library('pointer', 'MIT', { LICENSE: '../LICENSE' })], [], {}, own), /pointer 1\.0\.0/);
  assert.throws(() => document([library('unnamed', undefined, { LICENSE: LONG })], [], {}, own), /unnamed 1\.0\.0 \(no licence declared\)/);
});

test('a written exception gives the text, only while the library declares the same licence', () => {
  const exceptions = { bare: { declares: 'MIT', texts: ['bare-MIT'], why: 'made up' } };
  assert.match(document([library('bare', 'MIT')], [], exceptions, own), /^bare 1\.0\.0 \| MIT \| 1$/m);
  assert.throws(() => document([library('bare', 'GPL-2.0-only')], [], exceptions, own), /bare 1\.0\.0 \(GPL-2\.0-only\)/);
});

test('the same text is written once, for all who have it', () => {
  const text = document([library('one', 'MIT', { LICENSE: LONG }), library('two', 'MIT', { 'LICENSE.md': `${LONG}\n\n` }), library('three', 'ISC', { COPYING: `other ${LONG}` })], [], {}, own);
  assert.equal(text.split('Permission is hereby granted').length - 1, 2);
  assert.match(text, /^Text \d, of: one 1\.0\.0, two 1\.0\.0$/m);
});

test('a library only for tests or the build, or with types alone, is left out', () => {
  for (const name of ['app', 'tester', 'builder']) put(`node_modules/${name}/index.js`, '');
  put('node_modules/@types/app/index.d.ts', '');
  const packages = { '': {}, 'node_modules/app': { version: '1' }, 'node_modules/tester': { version: '1', dev: true }, 'node_modules/builder': { version: '1', devOptional: true }, 'node_modules/@types/app': { version: '1' } };
  assert.deepEqual(
    npmPackages({ packages }, home).map(({ name }) => name),
    ['app']
  );
});

const read = (file) => readFileSync(new URL(`../${file}`, import.meta.url), 'utf8');

test('every exception has its reason, and every text it names is there', () => {
  const { exceptions, extras } = JSON.parse(read('scripts/licences/list.json'));
  for (const [name, { why }] of Object.entries(exceptions)) assert.ok(why?.length > 20, name);
  for (const { texts = [] } of [...Object.values(exceptions), ...extras]) for (const text of texts) assert.ok(existsSync(new URL(`licences/${text}.txt`, import.meta.url)), text);
});

test('every Linux package carries the list, and each workflow that builds one makes it first', () => {
  const { linux } = JSON.parse(read('src-tauri/tauri.packages.conf.json')).bundle;
  for (const kind of ['deb', 'rpm', 'appimage']) assert.deepEqual(Object.values(linux[kind].files), ['third-party-licences.txt'], kind);
  assert.ok(read('flatpak/io.github.morgadoo.cortex-desktop.yml').includes(`install -Dm644 deb${Object.keys(linux.deb.files)[0]} /app/share/licenses/`));
  for (const name of ['release', 'smoke', 'flatpak']) {
    const workflow = read(`.github/workflows/${name}.yml`);
    const made = workflow.indexOf('third-party-licences.mjs src-tauri/third-party-licences.txt');
    assert.ok(made > 0 && made < workflow.indexOf('npx tauri build'), name);
  }
});

// Nothing in a release build starts it (task 4.8 of openspec/changes/trusted-packages brings it back).
test('no package carries the helper of the package store, and the list does not name it', () => {
  const makers = readdirSync(new URL('../.github/workflows/', import.meta.url)).filter((name) => read(`.github/workflows/${name}`).includes('tauri build'));
  assert.deepEqual(makers.sort(), ['flatpak.yml', 'release.yml', 'smoke.yml']);
  for (const file of [...makers.map((name) => `.github/workflows/${name}`), 'src-tauri/tauri.conf.json', 'src-tauri/tauri.packages.conf.json', 'src-tauri/tauri.llama.conf.json', 'scripts/licences/list.json'])
    assert.doesNotMatch(read(file), /package-relay|tauri\.relay/, file);
  assert.match(read('.github/workflows/release-deps.yml'), /run: scripts\/build-package-relay\.sh/);
});
