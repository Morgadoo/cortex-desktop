#!/usr/bin/env node
/**
 * Writes `latest.json`, which the app's updater reads, for the signed packages of a folder. Each link
 * names the release's own tag: "latest" is GitHub's newest stable release, so a preview linked through
 * it was never found. Refuses a signature that is not of the app's key, since every installed copy
 * would refuse that update; check-update-signatures.mjs then looks at the version each one names.
 *
 *   UPDATER_PUBKEY=… node scripts/release-manifest.mjs <folder> <version> <owner/repository>
 */
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

/** What the updater calls each package: its system, and how it was installed. */
const NAMES = [
  // Not the names that copies from before v1 ask for: theirs may be a system where this one does not open (updater.rs).
  [/_amd64\.AppImage$/, () => ['linux-x86_64-appimage-glibc2.39']],
  [/_amd64\.deb$/, () => ['linux-x86_64-deb']],
  [/\.x86_64\.rpm$/, () => ['linux-x86_64-rpm']],
  [/_(aarch64|x86_64)\.app\.tar\.gz$/, (arch) => [`darwin-${arch}`, `darwin-${arch}-app`]],
  [/_x64-setup\.exe$/, () => ['windows-x86_64', 'windows-x86_64-nsis']],
  [/\.msi$/, () => ['windows-x86_64-msi']],
];

/** Line `n` of a key or signature file, whose text Tauri keeps in base64. */
const line = (text, n) => Buffer.from(text.trim(), 'base64').toString('utf8').split('\n')[n].trim();
const keyId = (text) => Buffer.from(line(text, 1), 'base64').subarray(2, 10).toString('hex');

export function manifest(folder, version, repository, pubkey) {
  const platforms = {};
  for (const file of readdirSync(folder)) {
    const [pattern, names] = NAMES.find(([p]) => p.test(file)) ?? [];
    if (!pattern) continue;
    const signature = readFileSync(join(folder, `${file}.sig`), 'utf8').trim();
    if (keyId(signature) !== keyId(pubkey)) throw new Error(`release-manifest: ${file} is signed with a key that is not the app's`);
    const url = `https://github.com/${repository}/releases/download/v${version}/${file}`;
    for (const name of names(pattern.exec(file)[1])) platforms[name] = { signature, url };
  }
  if (!platforms['linux-x86_64-appimage-glibc2.39']) throw new Error('release-manifest: there is no AppImage to update to');
  return { version, pub_date: new Date().toISOString(), platforms };
}

if (import.meta.main) {
  const [folder, version, repository] = process.argv.slice(2);
  writeFileSync(join(folder, 'latest.json'), JSON.stringify(manifest(folder, version, repository, process.env.UPDATER_PUBKEY), null, 2));
}
