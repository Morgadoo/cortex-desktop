/** The release's signing job, run as the workflow has it, with key pairs made up here. */
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { createHash, createPublicKey, verify } from 'node:crypto';
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, before, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { manifest } from './release-manifest.mjs';

const root = fileURLToPath(new URL('..', import.meta.url));
const version = '0.7.0-beta.1';
const files = [`cortex_${version}_amd64.AppImage`, `cortex_${version}_amd64.deb`, `cortex-${version}-1.x86_64.rpm`, 'Cortex_aarch64.app.tar.gz', `Cortex_${version}_aarch64.dmg`, `Cortex_${version}_x64-setup.exe`];
const step = /- name: Sign, for this version\n[\s\S]*?run: \|\n([\s\S]*?)\n {6}- name:/.exec(readFileSync(join(root, '.github/workflows/release.yml'), 'utf8'))[1];
const lines = (text) => Buffer.from(text, 'base64').toString('utf8').split('\n');
let folder;
let packages;
const pubkey = (name) => readFileSync(join(folder, `${name}.key.pub`), 'utf8');
const sign = (key) =>
  spawnSync('bash', ['-ec', step], {
    cwd: folder,
    encoding: 'utf8',
    env: { PATH: process.env.PATH, HOME: folder, VERSION: version, TAURI_SIGNING_PRIVATE_KEY: key, TAURI_SIGNING_PRIVATE_KEY_PASSWORD: 'made-up' },
  });

before(() => {
  folder = mkdtempSync(join(tmpdir(), 'release-sign-'));
  packages = join(folder, 'packages');
  mkdirSync(packages);
  symlinkSync(join(root, 'node_modules'), join(folder, 'node_modules'));
  for (const name of ['app', 'other']) {
    execFileSync('node_modules/.bin/tauri', ['signer', 'generate', '--ci', '-p', 'made-up', '-w', join(folder, `${name}.key`)], { cwd: folder, stdio: 'ignore' });
  }
  for (const file of files) writeFileSync(join(packages, file), `made up: ${file}`);
});
after(() => rmSync(folder, { recursive: true, force: true }));

test('without a key nothing is signed and the job fails', () => {
  const run = sign('');
  assert.equal(run.status, 1);
  assert.match(run.stdout, /Nothing was published/);
  assert.deepEqual(readdirSync(packages).sort(), [...files].sort());
});

test('every update is signed for its version and linked to its own release', () => {
  const run = sign(readFileSync(join(folder, 'app.key'), 'utf8'));
  assert.equal(run.status, 0, run.stderr);
  assert.ok(!readdirSync(packages).includes(`Cortex_${version}_aarch64.dmg.sig`));
  const { platforms, ...rest } = manifest(packages, version, 'o/r', pubkey('app'));
  assert.equal(rest.version, version);
  writeFileSync(join(folder, 'latest.json'), JSON.stringify({ platforms, ...rest }));
  const guard = (offered) => spawnSync(process.execPath, [join(root, 'scripts/check-update-signatures.mjs'), join(folder, 'latest.json'), offered], { encoding: 'utf8' });
  assert.equal(guard(version).status, 0, guard(version).stderr);
  assert.equal(guard('0.7.0').status, 1);
  assert.deepEqual(Object.keys(platforms).sort(), ['darwin-aarch64', 'darwin-aarch64-app', 'linux-x86_64', 'linux-x86_64-appimage', 'linux-x86_64-deb', 'linux-x86_64-rpm', 'windows-x86_64', 'windows-x86_64-nsis']);
  const raw = Buffer.from(lines(pubkey('app'))[1], 'base64').subarray(10);
  const key = createPublicKey({ key: { kty: 'OKP', crv: 'Ed25519', x: raw.toString('base64url') }, format: 'jwk' });
  for (const { signature, url } of Object.values(platforms)) {
    const start = `https://github.com/o/r/releases/download/v${version}/`;
    assert.ok(url.startsWith(start), url);
    const [, one, comment, whole] = lines(signature);
    const bytes = Buffer.from(one, 'base64').subarray(10);
    const hash = createHash('blake2b512')
      .update(readFileSync(join(packages, url.slice(start.length))))
      .digest();
    assert.ok(verify(null, hash, key, bytes), `${url}: the file`);
    const trusted = Buffer.from(comment.replace('trusted comment: ', ''));
    assert.ok(verify(null, Buffer.concat([bytes, trusted]), key, Buffer.from(whole, 'base64')), `${url}: the version`);
  }
});

test('a manifest no installed copy could use is refused', () => {
  assert.throws(() => manifest(packages, version, 'o/r', pubkey('other')), /not the app's/);
  rmSync(join(packages, files[0]));
  assert.throws(() => manifest(packages, version, 'o/r', pubkey('app')), /no AppImage/);
});
