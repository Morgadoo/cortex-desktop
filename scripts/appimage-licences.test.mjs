/** The licences of Debian's libraries in the AppImage, on a made-up Debian and a made-up image. */
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { after, beforeEach, test } from 'node:test';
import { fileURLToPath } from 'node:url';

const script = fileURLToPath(new URL('appimage-licences.sh', import.meta.url));
const home = mkdtempSync(join(tmpdir(), 'appimage-licences-'));
after(() => rmSync(home, { recursive: true, force: true }));
const put = (path, text = 'made up') => {
  mkdirSync(dirname(join(home, path)), { recursive: true });
  writeFileSync(join(home, path), text);
};
const run = () => spawnSync('bash', [script, join(home, 'image'), join(home, 'debian')], { encoding: 'utf8', env: { PATH: `${join(home, 'bin')}:${process.env.PATH}` } });

beforeEach(() => {
  for (const folder of ['image', 'debian', 'bin']) rmSync(join(home, folder), { recursive: true, force: true });
  // Debian's database: who owns a file of this name.
  put('bin/dpkg-query', '#!/bin/bash\ncase "$2" in */libone.so.1) echo "libone1:amd64: /usr/lib/libone.so.1";; */plugin.so) echo "plugins:amd64: /usr/lib/x/plugin.so";; *) exit 1;; esac\n');
  chmodSync(join(home, 'bin/dpkg-query'), 0o755);
  put('image/usr/lib/libone.so.1');
  put('image/usr/lib/gstreamer-1.0/plugin.so');
  put('image/usr/lib/cortex/llama.cpp/libllama.so');
  put('image/usr/lib/libllama.so');
  put('image/usr/share/glib-2.0/schemas/gschemas.compiled');
  put('debian/usr/share/doc/libone1/copyright', "The text is in '/usr/share/common-licenses/LGPL-2.1'.\n");
  put('debian/usr/share/doc/plugins/copyright', 'See /usr/share/common-licenses/GPL-2.\n');
  put('debian/usr/share/common-licenses/LGPL-2.1', 'the whole LGPL');
  put('debian/usr/share/common-licenses/GPL-2', 'the whole GPL');
});

test('each package brings its copyright file, and the texts that these point to', () => {
  const { status, stderr } = run();
  assert.equal(status, 0, stderr);
  for (const name of ['libone1', 'plugins']) assert.ok(existsSync(join(home, 'image/usr/share/doc', name, 'copyright')), name);
  assert.equal(readFileSync(join(home, 'image/usr/share/common-licenses/LGPL-2.1'), 'utf8'), 'the whole LGPL');
  assert.ok(existsSync(join(home, 'image/usr/share/common-licenses/GPL-2')));
});

test('it stops, with the name, for a file of no package, a package with no copyright file, and a missing text', () => {
  put('image/usr/lib/libunknown.so');
  assert.match(run().stderr, /no Debian package has usr\/lib\/libunknown\.so/);
  rmSync(join(home, 'image/usr/lib/libunknown.so'));
  // The run that stopped may have put this package's file in the image, by the order of the folder.
  rmSync(join(home, 'image/usr/share/doc'), { recursive: true, force: true });
  rmSync(join(home, 'debian/usr/share/doc/plugins'), { recursive: true });
  assert.match(run().stderr, /plugins, which has usr\/lib\/gstreamer-1\.0\/plugin\.so, has no copyright file/);
  assert.equal(run().status, 1);
  put('debian/usr/share/doc/plugins/copyright', 'See /usr/share/common-licenses/MPL-2.0.\n');
  assert.match(run().stderr, /points to \/usr\/share\/common-licenses\/MPL-2\.0/);
  assert.equal(run().status, 1);
});

test('the AppImage is not made before its licences are in it', () => {
  const bundle = readFileSync(new URL('bundle-appimage.sh', import.meta.url), 'utf8');
  const at = bundle.indexOf('appimage-licences.sh" ./*.AppDir\n');
  assert.ok(at > 0 && at < bundle.indexOf('OUTPUT="$image"'));
});
