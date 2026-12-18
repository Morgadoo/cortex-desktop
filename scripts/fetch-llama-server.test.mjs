/**
 * Tests of scripts/fetch-llama-server.mjs: the platform names, the plan the pin gives each
 * platform, the files kept from an archive, and the checksum check of a download.
 *
 *   node --test scripts/
 */

import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import { download, llamaLicence, loadName, planFor, platformOf, selectFiles, tarCommand } from './fetch-llama-server.mjs';

const pins = JSON.parse(fs.readFileSync(new URL('../src-tauri/src/chat/models/local_models/llama-release.json', import.meta.url), 'utf8'));

test('every release target has a plan, and a prebuilt archive where llama.cpp publishes one', () => {
  for (const target of ['x86_64-unknown-linux-gnu', 'x86_64-pc-windows-msvc', 'aarch64-apple-darwin']) {
    const plan = planFor(pins, platformOf(target));
    assert.equal(plan.kind, 'archive', target);
    assert.match(plan.asset.sha256, /^[0-9a-f]{64}$/);
  }
  const intel = planFor(pins, platformOf('x86_64-apple-darwin'));
  assert.equal(intel.kind, 'source');
  assert.match(intel.commit, /^[0-9a-f]{40}$/);
  assert.throws(() => platformOf('riscv64gc-unknown-linux-gnu'), /no llama.cpp build/);
});

test('a library ships under the name the loader asks for', () => {
  assert.equal(loadName(['libllama.so', 'libllama.so.1', 'libllama.so.1.2.0']), 'libllama.so.1');
  assert.equal(loadName(['libllama.dylib', 'libllama.1.dylib', 'libllama.1.2.0.dylib']), 'libllama.1.dylib');
  assert.equal(loadName(['libggml-vulkan.so']), 'libggml-vulkan.so');
  assert.equal(loadName(['ggml-vulkan.dll']), 'ggml-vulkan.dll');
});

test('only the server, its libraries and the licences are kept, links as plain files', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'fetch-llama-'));
  try {
    for (const f of ['llama-server', 'llama-cli', 'libllama.so.1.2.0', 'libggml-vulkan.so', 'LICENSE', 'README.md']) {
      fs.writeFileSync(path.join(dir, f), f);
    }
    fs.symlinkSync('libllama.so.1.2.0', path.join(dir, 'libllama.so.1'));
    fs.symlinkSync('libllama.so.1', path.join(dir, 'libllama.so'));
    const kept = selectFiles(dir, 'linux').map(([from, name]) => [path.basename(from), name]);
    assert.deepEqual(kept, [
      ['libggml-vulkan.so', 'libggml-vulkan.so'],
      ['libllama.so.1.2.0', 'libllama.so.1'],
      ['LICENSE', 'LICENSE'],
      ['llama-server', 'llama-server'],
    ]);
    assert.throws(() => selectFiles(dir, 'windows'), /no llama-server.exe/);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('a download whose SHA-256 differs from the pin is refused and deleted', async () => {
  const body = Buffer.from('not the pinned archive');
  const server = http.createServer((_, res) => res.end(body));
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  const url = `http://127.0.0.1:${server.address().port}/llama.tar.gz`;
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'fetch-llama-'));
  const file = path.join(dir, 'llama.tar.gz');
  try {
    await assert.rejects(download(url, file, '0'.repeat(64)), /SHA-256/);
    assert.deepEqual(fs.readdirSync(dir), []);
    const good = createHash('sha256').update(body).digest('hex');
    await download(url, file, good);
    assert.equal(fs.readFileSync(file, 'utf8'), body.toString());
  } finally {
    server.close();
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test("a package without llama.cpp's licence file gets it from the notices", () => {
  const text = llamaLicence();
  assert.match(text, /^MIT License\n\nCopyright \(c\) \d{4}-\d{4} The ggml authors/);
  assert.throws(() => llamaLicence('# Third-party notices\n'), /no llama.cpp licence/);
  // A Windows checkout has CRLF line ends (seen in the V1.3 smoke run).
  const crlf = fs.readFileSync(path.join(import.meta.dirname, '../THIRD-PARTY-NOTICES.md'), 'utf8').replace(/\r?\n/g, '\r\n');
  assert.equal(llamaLicence(crlf), text);
});

test("Windows unpacks with the system's bsdtar, not a tar found first on PATH", () => {
  assert.equal(tarCommand('win32', { SystemRoot: 'C:\\Windows' }), 'C:\\Windows\\System32\\tar.exe');
  assert.equal(tarCommand('win32', {}), 'C:\\Windows\\System32\\tar.exe');
  assert.equal(tarCommand('linux', {}), 'tar');
  assert.equal(tarCommand('darwin', {}), 'tar');
});
