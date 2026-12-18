#!/usr/bin/env node
/**
 * Puts the pinned `llama-server` (decision B6, R5.12) in `src-tauri/llama.cpp/`, where the
 * packages take it from (`src-tauri/tauri.llama.conf.json`), so an installed Cortex runs its
 * built-in models with no download. The release workflow and developers both run it.
 *
 *   node scripts/fetch-llama-server.mjs                       # this computer's platform
 *   node scripts/fetch-llama-server.mjs --target x86_64-pc-windows-msvc
 *   node scripts/fetch-llama-server.mjs --out <dir> --cache <dir>
 *
 * The one pin is `src-tauri/src/chat/models/local_models/llama-release.json`, which the app's
 * fallback download and the Flatpak manifest use too. A prebuilt archive is refused unless its
 * SHA-256 matches the pin. A platform llama.cpp publishes no build for (Intel Macs) is built
 * from the pinned commit, checked by its id, as a single static binary on the processor.
 *
 * Only the server, its shared libraries and the licences are kept; the other tools in the
 * archive are left out. Library links become plain files under the name the loader asks for
 * (`libllama.so.1`, `libllama.1.dylib`), since installers copy links as duplicate files.
 */

import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const PINS = path.join(ROOT, 'src-tauri/src/chat/models/local_models/llama-release.json');
const RELEASES = 'https://github.com/ggml-org/llama.cpp/releases/download';

/** Rust target triples, and `process` names, to the pin file's `os` and `arch`. */
export function platformOf(target) {
  const arch = /^(x86_64|aarch64)-/.exec(target)?.[1];
  const osName = target.includes('-linux-') ? 'linux' : target.includes('-windows-') ? 'windows' : target.includes('-apple-darwin') ? 'macos' : undefined;
  if (!arch || !osName) throw new Error(`fetch-llama-server: no llama.cpp build for ${target}`);
  return { os: osName, arch };
}

function hostTarget() {
  const arch = { x64: 'x86_64', arm64: 'aarch64' }[process.arch] ?? process.arch;
  const tail = { linux: 'unknown-linux-gnu', win32: 'pc-windows-msvc', darwin: 'apple-darwin' };
  return `${arch}-${tail[process.platform] ?? process.platform}`;
}

/** What the pin says for a platform: a prebuilt archive, or the commit to build from. */
export function planFor(pins, { os: osName, arch }) {
  const asset = pins.assets.find((a) => a.os === osName && a.arch === arch);
  if (asset) return { kind: 'archive', tag: pins.tag, asset };
  const built = pins.source?.builds?.some((b) => b.os === osName && b.arch === arch);
  if (built) return { kind: 'source', tag: pins.tag, ...pins.source };
  throw new Error(`fetch-llama-server: ${pins.tag} pins no build for ${osName} ${arch}`);
}

export function sha256(file) {
  return createHash('sha256').update(fs.readFileSync(file)).digest('hex');
}

const BINARY = (osName) => (osName === 'windows' ? 'llama-server.exe' : 'llama-server');
const LIBRARY = /\.(so(\.\d+)*|dylib|dll)$/;
const LICENCE = /^LICEN[CS]E/i;

/** The name a library is loaded by, among the names it has (its file and the links to it):
 * not the bare development name (`libllama.so`, `libllama.dylib`) when another exists, and the
 * shortest of the rest (`libllama.so.1`, not `libllama.so.1.2.0`). */
export function loadName(names) {
  const bare = (n) => /\.so$/.test(n) || /^[^.]+\.dylib$/.test(n);
  const versioned = names.filter((n) => !bare(n));
  const pick = versioned.length ? versioned : names;
  return [...pick].sort((a, b) => a.length - b.length || a.localeCompare(b))[0];
}

/** The files of `dir` to ship, as `[source file, name in the bundle]`. */
export function selectFiles(dir, osName) {
  const names = new Map(); // real file -> every name pointing at it
  for (const name of fs.readdirSync(dir)) {
    const full = path.join(dir, name);
    const stat = fs.lstatSync(full);
    if (!stat.isSymbolicLink() && !stat.isFile()) continue;
    const real = fs.realpathSync(full);
    if (path.dirname(real) !== fs.realpathSync(dir)) continue; // a link out of the folder
    names.set(real, [...(names.get(real) ?? []), name]);
  }
  const out = [];
  for (const [real, all] of names) {
    const base = path.basename(real);
    if (base === BINARY(osName) || LICENCE.test(base)) out.push([real, base]);
    else if (all.some((n) => LIBRARY.test(n))) out.push([real, loadName(all)]);
  }
  if (!out.some(([, n]) => n === BINARY(osName))) {
    throw new Error(`fetch-llama-server: ${dir} has no ${BINARY(osName)}`);
  }
  return out.sort((a, b) => a[1].localeCompare(b[1]));
}

/**
 * llama.cpp's MIT licence, as `THIRD-PARTY-NOTICES.md` quotes it under "## llama.cpp". Git on
 * Windows checks the file out with CRLF line ends, so they are read as LF.
 */
export function llamaLicence(notices = fs.readFileSync(path.join(ROOT, 'THIRD-PARTY-NOTICES.md'), 'utf8')) {
  const text = /## llama\.cpp\n[\s\S]*?```\n([\s\S]*?)```/.exec(notices.replace(/\r\n/g, '\n'))?.[1];
  if (!text?.startsWith('MIT License')) throw new Error('fetch-llama-server: THIRD-PARTY-NOTICES.md has no llama.cpp licence');
  return text;
}

/** The folder under `dir` that holds the binary, at most three folders down. */
function findHome(dir, binary, depth = 3) {
  if (fs.existsSync(path.join(dir, binary))) return dir;
  if (depth === 0) return undefined;
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    if (!e.isDirectory()) continue;
    const found = findHome(path.join(dir, e.name), binary, depth - 1);
    if (found) return found;
  }
  return undefined;
}

export async function download(url, file, expected) {
  if (fs.existsSync(file) && sha256(file) === expected) return;
  console.log(`fetch-llama-server: downloading ${url}`);
  const response = await fetch(url);
  if (!response.ok) throw new Error(`fetch-llama-server: ${url} answered ${response.status}`);
  const part = `${file}.part`;
  fs.writeFileSync(part, Buffer.from(await response.arrayBuffer()));
  const got = sha256(part);
  if (got !== expected) {
    fs.rmSync(part);
    throw new Error(`fetch-llama-server: ${path.basename(file)} has SHA-256 ${got}, pinned ${expected}`);
  }
  fs.renameSync(part, file);
}

/**
 * The `tar` to unpack with. On Windows, the system's own bsdtar: in a Git Bash shell (the CI's
 * `shell: bash`) `tar` is Git's GNU tar, which reads `D:\...` as a remote host and cannot open
 * a zip (seen in the V1.3 smoke run).
 */
export function tarCommand(platform = process.platform, env = process.env) {
  return platform === 'win32' ? path.win32.join(env.SystemRoot ?? 'C:\\Windows', 'System32', 'tar.exe') : 'tar';
}

function unpack(archive, into) {
  fs.mkdirSync(into, { recursive: true });
  if (!archive.endsWith('.zip')) {
    execFileSync(tarCommand(), ['-xzf', archive, '-C', into], { stdio: 'inherit' });
  } else if (process.platform === 'win32' || process.platform === 'darwin') {
    execFileSync(tarCommand(), ['-xf', archive, '-C', into], { stdio: 'inherit' }); // bsdtar reads zip
  } else {
    execFileSync('unzip', ['-q', archive, '-d', into], { stdio: 'inherit' });
  }
}

/** Builds `llama-server` from the pinned commit: static, on the processor (Metal off: Intel
 * Macs have no Apple GPU, and their AMD cards are slower than the CPU path in llama.cpp). */
function buildFromSource(plan, platform, work, target) {
  const src = path.join(work, 'src');
  const git = (...args) => execFileSync('git', ['-C', src, ...args], { stdio: 'inherit' });
  fs.mkdirSync(src, { recursive: true });
  git('init', '-q');
  git('fetch', '-q', '--depth', '1', plan.repository, plan.commit);
  git('-c', 'advice.detachedHead=false', 'checkout', '-q', 'FETCH_HEAD');
  const head = execFileSync('git', ['-C', src, 'rev-parse', 'HEAD']).toString().trim();
  if (head !== plan.commit) throw new Error(`fetch-llama-server: got ${head}, pinned ${plan.commit}`);
  const build = path.join(work, 'build');
  const flags = [
    '-DCMAKE_BUILD_TYPE=Release',
    '-DBUILD_SHARED_LIBS=OFF',
    '-DLLAMA_BUILD_SERVER=ON',
    '-DLLAMA_BUILD_TESTS=OFF',
    '-DLLAMA_BUILD_EXAMPLES=OFF',
    '-DLLAMA_OPENSSL=OFF',
    '-DLLAMA_CURL=OFF',
    '-DGGML_NATIVE=OFF',
    '-DGGML_METAL=OFF',
  ];
  if (platform.os === 'macos') {
    flags.push(`-DCMAKE_OSX_ARCHITECTURES=${platform.arch === 'aarch64' ? 'arm64' : 'x86_64'}`);
    flags.push('-DCMAKE_OSX_DEPLOYMENT_TARGET=11.0');
  }
  console.log(`fetch-llama-server: building llama-server ${plan.tag} for ${target}`);
  execFileSync('cmake', ['-S', src, '-B', build, ...flags], { stdio: 'inherit' });
  const jobs = process.env.CMAKE_BUILD_PARALLEL_LEVEL ?? String(Math.max(1, os.availableParallelism?.() ?? os.cpus().length));
  execFileSync('cmake', ['--build', build, '--config', 'Release', '--target', 'llama-server', '-j', jobs], {
    stdio: 'inherit',
  });
  const home = findHome(path.join(build, 'bin'), BINARY(platform.os)) ?? findHome(build, BINARY(platform.os));
  if (!home) throw new Error('fetch-llama-server: the build made no llama-server');
  fs.copyFileSync(path.join(src, 'LICENSE'), path.join(home, 'LICENSE'));
  return home;
}

function parseArgs(argv) {
  const args = { target: hostTarget(), out: path.join(ROOT, 'src-tauri/llama.cpp'), source: false };
  args.cache = path.join(ROOT, 'src-tauri/target/llama.cpp-downloads');
  for (let i = 0; i < argv.length; i++) {
    const flag = argv[i];
    if (flag === '--from-source') args.source = true;
    else if (['--target', '--out', '--cache'].includes(flag) && argv[i + 1]) args[flag.slice(2)] = argv[++i];
    else throw new Error(`fetch-llama-server: unknown argument ${flag} (see the file's opening comment)`);
  }
  return args;
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  const pins = JSON.parse(fs.readFileSync(PINS, 'utf8'));
  const platform = platformOf(args.target);
  let plan = planFor(pins, platform);
  if (args.source) plan = { kind: 'source', tag: pins.tag, ...pins.source };
  const out = path.resolve(args.out);
  fs.mkdirSync(args.cache, { recursive: true });
  const work = fs.mkdtempSync(path.join(args.cache, 'work-'));
  try {
    let home;
    if (plan.kind === 'archive') {
      const archive = path.join(args.cache, plan.asset.name);
      await download(`${RELEASES}/${plan.tag}/${plan.asset.name}`, archive, plan.asset.sha256);
      unpack(archive, work);
      home = findHome(work, BINARY(platform.os));
      if (!home) throw new Error(`fetch-llama-server: ${plan.asset.name} has no ${BINARY(platform.os)}`);
    } else {
      home = buildFromSource(plan, platform, work, args.target);
    }
    const files = selectFiles(home, platform.os);
    fs.rmSync(out, { recursive: true, force: true });
    fs.mkdirSync(out, { recursive: true });
    for (const [from, name] of files) {
      fs.copyFileSync(from, path.join(out, name));
      fs.chmodSync(path.join(out, name), LICENCE.test(name) ? 0o644 : 0o755);
    }
    // The Windows archive has no llama.cpp licence of its own: take the text from the notices.
    if (!fs.existsSync(path.join(out, 'LICENSE'))) {
      fs.writeFileSync(path.join(out, 'LICENSE'), llamaLicence());
    }
    // Which build this is, for a person looking at an installed copy.
    const what = plan.kind === 'archive' ? `${plan.asset.name} sha256 ${plan.asset.sha256}` : `commit ${plan.commit}`;
    fs.writeFileSync(path.join(out, 'VERSION.txt'), `llama.cpp ${plan.tag} for ${args.target}: ${what}\n`);
    const size = files.reduce((n, [from]) => n + fs.statSync(from).size, 0);
    console.log(`fetch-llama-server: ${files.length} files, ${(size / 1e6).toFixed(1)} MB in ${out}`);
  } finally {
    fs.rmSync(work, { recursive: true, force: true });
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((e) => {
    console.error(e.message);
    process.exit(1);
  });
}
