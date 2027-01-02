#!/usr/bin/env node
/**
 * Stops a release that no installed copy would take: the updater refuses a signature that does not name
 * the version offered (`requireSignedVersion` in tauri.conf.json). Needs no key, and does not check the
 * signature itself.
 *
 *   node scripts/check-update-signatures.mjs <latest.json> <version>
 */
import { readFileSync } from 'node:fs';

const [file, version] = process.argv.slice(2);
if (!version) throw new Error('usage: check-update-signatures.mjs <latest.json> <version>');
const manifest = JSON.parse(readFileSync(file, 'utf8'));
const updates = Object.entries(manifest.platforms ?? {});
const wrong = updates.length ? [] : ['it offers no update'];
if (manifest.version !== version) wrong.push(`it offers ${manifest.version}`);
for (const [name, { signature }] of updates) {
  const comment = /^trusted comment: (.*)$/m.exec(Buffer.from(signature, 'base64').toString('utf8'))?.[1] ?? '';
  const signed = comment.split('\t').find((field) => field.startsWith('version:'));
  if (signed !== `version:${version}`) wrong.push(`the signature of ${name} names ${signed ?? 'no version'}`);
}
if (wrong.length) {
  console.error(`::error::latest.json is not for ${version}: ${wrong.join('; ')}. Nothing was published.`);
  process.exit(1);
}
