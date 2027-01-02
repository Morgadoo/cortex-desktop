# Releasing Cortex

Releases are GitHub releases of this repository. A tag push builds the app for Linux, signs the
update packages, and publishes them with the manifest the app's updater reads. Installed copies find
the new version on their own, except the Flatpak.

macOS and Windows are built and published too only when the repository variable
`RELEASE_ALL_PLATFORMS` is `true` (**Settings → Secrets and variables → Actions → Variables**).

## Channels

| Channel | Gets | Reads |
|---|---|---|
| **Stable** | Published releases (`v0.6.0`) | `releases/latest/download/latest.json`: GitHub's "latest" release, which is never a pre-release |
| **Preview** | Pre-releases too (`v0.6.0-beta.1`), as soon as they are out | `releases/download/updater/preview.json`: a file on the rolling `updater` release that every release, stable or preview, replaces |

The user picks a channel in **Settings → General → Update channel**. Until they choose, a copy
follows the kind of build it is: a preview build follows Preview, a stable build Stable. The app
looks at start (unless that is turned off, same page) and from **Check for Updates** in the app
menu and the tray.

Updates only go forward. Someone on `0.6.0-beta.2` who switches back to Stable stays where they
are until a stable release newer than that (`0.6.0`) comes out.

**Until versão pessoal 1, tag nothing** ([`versao-pessoal-1.md`](versao-pessoal-1.md), decision F2
in `docs/reports/DECISOES.md`). Any tag, a pre-release too, replaces the `updater` release's
manifest that installed betas read. `v0.6.0-beta.3` is a test build without an upgrade path: its
data is not migrated. Versão pessoal 1 is the first release whose data later versions migrate.

## One-time setup

Update packages are signed, and the app installs only what verifies against the public key it
was built with. Make a key pair once, and keep the private key safe: losing it means installed
copies can no longer take updates.

1. Make the key pair (it asks for a password):

   ```sh
   npx tauri signer generate -w ~/.tauri/cortex.key
   ```

2. In the repository's **Settings → Environments**, make the environment `release` with yourself as a
   required reviewer and only tags `v*` allowed, and add to it:
   - the secret `TAURI_SIGNING_PRIVATE_KEY`: the contents of `~/.tauri/cortex.key`;
   - the secret `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`: its password.

   Not as secrets of the repository, which every workflow can read. In **Secrets and variables →
   Actions → Variables**, add `UPDATER_PUBKEY`: the contents of `~/.tauri/cortex.key.pub`.

3. Put the same public key in `plugins.updater.pubkey` in `src-tauri/tauri.conf.json`, so builds
   made outside the release workflow trust your releases too. (Release builds get it from
   `UPDATER_PUBKEY` either way.)

The release workflow stops at its first job, with a message, until the variable and an environment
that waits for a reviewer exist. It cannot see there whether the key is in it: without the key it stops
after the approval, with nothing published.

## Making a release

First update the copy of [models.dev](https://models.dev) that the app ships, so that it knows the
models launched since, and review the diff: it has one model a line. The app never fetches it.

```sh
python3 scripts/sync-model-catalog.py
```

```sh
node scripts/set-version.mjs 0.6.0-beta.1   # or 0.6.0 for a stable release
git commit -am "Cortex 0.6.0-beta.1"
git tag v0.6.0-beta.1
git push origin HEAD v0.6.0-beta.1
```

`set-version.mjs` writes the version into `package.json`, `tauri.conf.json` and `Cargo.toml`
(and their lock files); the workflow refuses a tag that does not match all of them, since a
release whose version did not change is one no installed copy would take.

`.github/workflows/release.yml` then:

1. checks the version and the setup;
2. builds Linux, and macOS (Apple silicon and Intel) and Windows if asked, and the Flatpak
   (`.github/workflows/flatpak.yml`), with no key and no right to write to the repository;
3. **waits for your approval**, once: in the run, **Review deployments → `release` → Approve and
   deploy**. Then the job `sign`, which compiles nothing, signs the packages for this version, writes
   `latest.json` with `scripts/release-manifest.mjs`, and stops if a signature in it does not name this
   version, which every installed copy would refuse (`scripts/check-update-signatures.mjs`);
4. publishes everything as one release, with notes generated from the merged pull requests: GitHub's
   latest when it is stable, a pre-release when the version has a pre-release part (`-beta.1`, `-rc.1`);
5. copies its `latest.json` to `preview.json` on the `updater` release.

Nothing reaches users until step 4, and a build that fails or is not approved leaves no release.

The signing in a job of its own has not run on GitHub yet. On macOS the workflow also makes the update's
archive (`.app.tar.gz`) itself, and nobody has tried an update from it: prove one before you publish macOS.

A release uses no saved Rust build, and checks what the build would otherwise download unchecked:
`scripts/fetch-sherpa-libs.sh` pins the speech libraries, and `scripts/fetch-appimage-tools.sh` the
programs that make the AppImage. Each stops when `Cargo.lock` or `package-lock.json` has another version
than the one it pins. The candidates of `smoke.yml` are built the same way. `scripts/test_workflows.py`
checks that, and that every action is named by its full commit.

The Linux build installs what it needs with `scripts/linux-release-deps.sh`, which the
"Release dependencies" workflow also runs, on the same runner image, before compiling the speech
engine, on pull requests that change it, `release.yml` or `src-tauri/Cargo.toml`.

## Proving a Linux package (V1.3L)

`e2e/package-smoke/run.sh PACKAGE OUT` proves one built package on throwaway profiles: the essential
journeys, the everyday suite, what a chat makes drawn on screen, a data folder from before v1 kept
and one from a newer version refused. It writes `OUT/result.md` with the file, its SHA-256, the
commit, how it was built (`CORTEX_SMOKE_BUILT`) and every step, and it installs nothing. It needs
what the user journeys need.

The program of a local AppImage is linked against this computer's glibc, which may be newer than the
oldest system supported, so it proves the procedure only. CI builds a candidate on the release's own Linux
runner, with the same scripts, and publishes nothing (it has no update signature):

```sh
gh workflow run smoke.yml --ref master -f platforms=linux
gh run download <run> -n installers-linux -D /tmp/candidate   # the AppImage, webdriver.tar.gz and their SHA256SUMS
CORTEX_SMOKE_DRIVER=/tmp/candidate/webdriver.tar.gz CORTEX_SMOKE_MODEL=/tmp/model.gguf CORTEX_SMOKE_BUILT="CI run <run>" e2e/package-smoke/run.sh /tmp/candidate/cortex_*.AppImage /tmp/proof-appimage
```

The driver matters: the package brings the WebKit of Debian 13, and a `WebKitWebDriver` of another
version starts the app but never sees its page, so every step says that the app did not start.

The file to hand over comes from the release workflow. To build one here, for the procedure:

```sh
scripts/fetch-sherpa-libs.sh && export SHERPA_ONNX_ARCHIVE_DIR="$PWD/src-tauri/target/prebuilt"
node scripts/fetch-llama-server.mjs --target x86_64-unknown-linux-gnu
python3 scripts/build-package-list.py --download --out src-tauri/package-list.gz
node scripts/third-party-licences.mjs src-tauri/third-party-licences.txt
npx tauri build --no-bundle --target x86_64-unknown-linux-gnu --config src-tauri/tauri.llama.conf.json --config src-tauri/tauri.packages.conf.json
# In a Debian 13 container; CONTAINER=podman uses that in place of Docker.
scripts/bundle-appimage.sh --config src-tauri/tauri.llama.conf.json --config src-tauri/tauri.packages.conf.json
# CORTEX_SMOKE_MODEL adds the no-model and local-answer steps, with the network cut off: the small
# GGUF .github/workflows/smoke.yml pins.
CORTEX_SMOKE_MODEL=/tmp/model.gguf CORTEX_SMOKE_BUILT="local build" e2e/package-smoke/run.sh src-tauri/target/x86_64-unknown-linux-gnu/release/bundle/appimage/cortex_*.AppImage /tmp/proof-appimage
```

For a Flatpak, `PACKAGE` is the `.flatpak` from CI, installed in an installation made for the proof
(the commands are at the top of the script). `e2e/user-journeys/run.sh package-isolation` asks the
running app what its commands can reach and whether it asks first.

## The release smoke test (before v1)

`.github/workflows/smoke.yml` ("Release smoke") builds the installers the way the release
workflow does, installs them on fresh Windows and macOS runners and drives the installed app.
It publishes nothing. **It must be green on Windows, macOS on Apple silicon and macOS on Intel
before versão pessoal 1 is tagged** (blocker 4 of [`versao-pessoal-1.md`](versao-pessoal-1.md)),
and again before any release that changes packaging, `llama-server` or the first run.

Run it from **Actions → Release smoke → Run workflow** (or
`gh workflow run smoke.yml --ref <branch>`), or put the `smoke` label on a pull request: it then
runs on that pull request's pushes too. A manual run can name an earlier run's id in
`installers_from_run` to repeat the checks on its installers without building again, and
`platforms` picks the systems (`windows,macos-arm64,macos-x64`).

Each system builds in about half an hour. Then it:

1. installs the MSI silently, checks that it holds `llama-server.exe`, and removes it (Windows);
2. installs the NSIS installer with `/S`, or opens the DMG and copies `Cortex.app` to a folder
   of Applications, with the quarantine flag a browser download would leave. Gatekeeper's
   verdict and the signatures go to `gatekeeper.txt`, then the flag is taken off, which is what
   a person's right-click → Open does;
3. runs `e2e/release-smoke/smoke.py` on an empty profile three times: the welcome opens by
   itself; the test model (`e2e/user-journeys/mock_model.py`) answers a chat; with Privado on
   and the network blocked for the app (a firewall rule per program on Windows, `sandbox-exec`
   with `e2e/release-smoke/offline.sb` on macOS, each checked on `curl` first), a tiny model
   (SmolLM2 135M, pinned by SHA-256) answers on the `llama-server` in the package, which the
   app's log names.

On Windows the app is driven through `tauri-driver` and Edge's WebDriver. The app's own WebView2
arguments replace the debugging port that Edge's WebDriver asks for, so the workflow sets it
through WebView2's machine policy on the runner (never do that on a computer of your own). On
macOS, which has no WebDriver for its web view, the app is driven through the accessibility tree
(`e2e/release-smoke/ax.swift`), with the runner's preinstalled Python. The
run's artifacts hold the installers and their sizes (`installers-<system>`), and the
screenshots, the app's logs, `summary.txt` and `gatekeeper.txt` (`smoke-<system>`). The job
summary lists the sizes and each step's `pass` or `FAIL`.

To run the checks yourself on Linux against a build, with `tauri-driver` and `WebKitWebDriver`
installed and `llama-server` copied to `src-tauri/target/debug/llama.cpp/`:
`CORTEX_SMOKE_MODEL=<a .gguf> e2e/user-journeys/run.sh package-local`. `smoke.py` replaces the app's
profile folders and saves a test key in the keychain; this runs it with a profile, a session bus and a
keychain of its own. By itself it refuses to run outside CI unless `CORTEX_SMOKE_THROWAWAY_HOME=1` and
`CORTEX_SMOKE_THROWAWAY_KEYCHAIN=1` say that both are throwaway ones: another `HOME` alone is not
another keychain.

## What to know

- **Linux emoji.** Neither package bundles a colour emoji font. The Flatpak uses
  WebKitGTK in the GNOME runtime; Flatpak exposes host fonts to its fontconfig
  automatically. The AppImage uses the host's installed fonts through fontconfig.
  Check `fc-match 'Noto Color Emoji'` on the host and verify a colour glyph (🌍)
  in Chat and in a code block in each package. If the match is a text font and
  glyphs are missing, install Noto Color Emoji on the host and restart Cortex.

- **Code signing.** The workflow builds without an Apple Developer ID or a Windows certificate:
  macOS builds are signed ad hoc, so the first launch needs right-click → Open; Windows shows a
  SmartScreen notice. This is separate from update signing, which is always on. To sign and
  notarize, add Apple's and Microsoft's certificates as secrets and drop the overrides in
  `src-tauri/tauri.github.conf.json`.
- **Windows installers.** A stable release has an NSIS installer (`setup.exe`, the one the
  updater uses) and an MSI. A pre-release has only the NSIS installer, since an MSI's version
  cannot carry a pre-release part such as `-beta.2`.
- **A failed build.** A re-run builds the same commit with the same workflow, so after a fix, tag the
  next version (`0.6.0-beta.3`). If only the last job failed after it made the release, delete that
  release, not its tag, and re-run the job: it refuses to add to a release that exists.
- **`llama-server` in the packages (R5.12).** Every package carries the pinned `llama-server`
  of llama.cpp (decision B6), so a fresh install runs Privado's built-in models with no
  download. Before `tauri build`, the workflow runs
  `node scripts/fetch-llama-server.mjs --target <triple>`, which reads the one pin
  (`src-tauri/src/chat/models/local_models/llama-release.json`, which the Flatpak manifest and the
  app's fallback download share), downloads the release archive, refuses it unless its SHA-256
  matches, and keeps the server, its libraries and the licences in `src-tauri/llama.cpp/`.
  `src-tauri/tauri.llama.conf.json` puts that folder in the package's resources and adds the
  libraries it needs from the system to the `.deb` and `.rpm` (OpenMP, OpenSSL and the Vulkan
  loader, without which the app does not start). The build is the one R5.2 runs: Vulkan on Linux and Windows, Metal on Apple
  silicon. Intel Macs have no prebuilt archive, so the script builds `llama-server` there from
  the pinned commit (static, on the processor). The app looks for its own copy first and
  downloads only when it has none. To build a package with it yourself:
  `node scripts/fetch-llama-server.mjs`, then
  `npx tauri build --config src-tauri/tauri.llama.conf.json`. A plain `tauri build` makes a
  package without it, which downloads it on first use.
- **The list of reported packages (V1.8).** The page "Code packages" compares on the person's
  computer with a list that every package carries, 3.5 MB on 31 December 2026. One job of the run,
  `.github/workflows/package-list.yml`, makes it from OSV's public files with
  `scripts/release-package-list.sh`, and every package of the release gets the same file through
  `src-tauri/tauri.packages.conf.json`. The release keeps it as `package-list.gz`. If OSV's files
  cannot be fetched, or give a list far too short, the job takes the one of the last release that
  has it and leaves a warning in the run; with neither, the release stops. A package built without
  the list works, and the page says that there is no list to compare with.
- **The helper of the package store (V1.9).** The packages do not carry `cortex-package-relay`, through
  which isolated commands will reach the store: the store is off in release builds, so nothing would
  start it. It comes back with task 4.8 of `openspec/changes/trusted-packages/`. Until then the workflow
  "Release dependencies" keeps building it with `scripts/build-package-relay.sh`, which stops when it is
  not static, and `src-tauri/tauri.relay.conf.json` is kept to put it in the packages.
- **Dictation (R7.14).** The release overlay also enables `local-models` for whisper.cpp.
  Building it requires CMake and a C++ compiler. The Cargo configuration uses the
  binding crate's bundled declarations so that libclang is optional.
  Cortex downloads verified multilingual Q5 weights on first local use if no speech model is installed. Plain
  Cargo builds keep Candle Whisper and download the corresponding unquantised model.
- **Package size.** `llama-server` makes every package bigger: on Linux the folder is about
  64 MB unpacked (the server, the Vulkan backend and one processor backend per CPU family), and
  the `.deb` grows by about 25 MB; the Windows and macOS packages grow by similar amounts.
  Changing the pinned version: update the tag and the checksums in `llama-release.json` and in
  the Flatpak manifest (a test checks they agree), and the commit for the source build.
- **Linux.** The AppImage updates itself; `.deb` and `.rpm` installs are updated by installing
  the new package.
- **Flatpak.** `flatpak/` holds the manifest, desktop entry and metainfo; the package is the
  Linux build's `.deb` on the GNOME runtime, with the tray icon's library from Flathub's shared
  modules. Inside a Flatpak the app's own updater stands aside and says so: Flatpak updates it.
  To build one yourself: `npx tauri build --bundles deb`, then
  `scripts/build-flatpak.sh src-tauri/target/release/bundle/deb/*.deb`; install it with
  `flatpak install --user Cortex.flatpak`. Actions → Flatpak → Run workflow builds one from any
  branch. Its permissions are listed, with a reason each, in the manifest. Commands run inside the
  Flatpak's own sandbox, where bubblewrap and the Podman workbench are not available: each run asks
  first and can then reach the home folder, the network and the keyring. The GNOME runtime has no
  `git`, so Code does not work there.
- **A required update.** Add `"minimum_supported_version": "0.6.0"` to a release's
  `latest.json` (and to `preview.json`) to make every older copy update before it can be used.
- **Forks.** The workflow builds the app to read releases from the repository it runs in
  (`CORTEX_RELEASES_REPO`), so a fork with its own key publishes and updates on its own.
- **Testing an update.** Run a build with `CORTEX_UPDATE_MANIFEST_URL` set to any manifest to
  see what it would offer.

## The WebKit of the AppImage

The `.deb` and the `.rpm` use the system's WebKit, and the Flatpak that of the GNOME runtime. The AppImage
brings its own, from the system it is bundled on. The program is compiled on Ubuntu 22.04, whose WebKit has
had no security fixes since January 2026, so `scripts/bundle-appimage.sh` bundles it in a Debian 13
container, with the packages that Debian has on that day. It stops when it cannot read Debian's security
updates, or when the WebKit in the AppImage is not the one Debian gave. That WebKit changes only with a
release of Cortex: a serious advisory for `webkit2gtk` in Debian asks for a new one.

- **The oldest system** is one with glibc 2.39: Ubuntu 24.04, Debian 13, Fedora 40. On an older one the
  AppImage says so and closes (`scripts/appimage-old-system.sh`).
- **Updates.** The manifest names the AppImage `linux-x86_64-appimage-glibc2.39`. The AppImages from before
  v1 look for another name, so they are offered nothing, on any system, and v1 is downloaded by hand. When a
  newer glibc is needed, change the name again, in `updater.rs` and `release-manifest.mjs`.
- **Sound.** WebKit plays and records through GStreamer, whose plugins Tauri leaves out: without them a
  sound closes the page and no microphone opens. `src-tauri/tauri.appimage.conf.json` names the ones that
  Cortex needs, all under the LGPL: WAV, MP3, Ogg (Opus, Vorbis, Theora) and FLAC, and PulseAudio, which
  PipeWire also answers. PulseAudio's library brings LAME, without which there is no sound and no microphone:
  Debian lists one of its files as "GPL-1+", which allows Cortex's GPL-3.0. H.264, AAC, VP8 and VP9 are not
  there, so the app converts such a video with the system's `ffmpeg`. The system voice needs the system's
  Flite. The step `package` of the proof above plays and records a sound.
- **The system's programs.** Cortex starts the system's git, Python, `ffmpeg` and browser, which stop when they
  are given the image's libraries. So the AppImage sets no `LD_LIBRARY_PATH`: each of its files finds the
  libraries by its own path, which `scripts/bundle-appimage.sh` writes and checks. GTK's and GStreamer's
  variables stay, as WebKit needs them, except for what opens a file or a link (`scripts/appimage-xdg-open.sh`).
- **NVIDIA.** Not tried. For a blank or closing window, Tauri's documentation gives
  `__NV_DISABLE_EXPLICIT_SYNC=1` for Wayland first, then `WEBKIT_DISABLE_DMABUF_RENDERER=1`.

## The licences of the libraries

Each Linux package carries `third-party-licences.txt`, which `scripts/third-party-licences.mjs` makes before
the build: every Rust and npm library in it, with its version, licence and text. It is in
`/usr/share/doc/cortex/` in the `.deb` and the AppImage, in `/usr/share/licenses/cortex/` in the `.rpm`, and
in `/app/share/licenses/io.github.morgadoo.cortex-desktop/` in the Flatpak.

A library with no licence text stops the script, in the pull request first (CI's webview job). Look for the
text in the library's own repository, put it in `scripts/licences/`, and write the exception with its reason
in `scripts/licences/list.json`. That file also names what no lock file does: what `sherpa-onnx` and
`llama.cpp` contain, and the Rust standard library of the app and of `js-runtime.wasm`. The script stops when
one of these changes version: see what the new one contains, and update the file.

`js-runtime.wasm` also holds what Rust links for its target: `wasi-libc`, `compiler_builtins`, `wasip2` and
`wit-bindgen`. With another Rust, build it with `-Clink-arg=-Map=<file>`, which changes none of its bytes, and
compare that list with the map. The commit of `wasi-libc` is in the `VERSION` of the wasi-sdk that Rust's own
build names (`src/ci/docker/host-x86_64/dist-various-2/Dockerfile`).

The app's own program holds C code that its crates bring. Some notices stand only at the top of those files: the
list has them for `ring`, `aws-lc-sys`, `esaxx-rs` and `whisper-rs-sys`, and names SQLite and the Vulkan headers
(`scripts/linux-release-deps.sh`). The script does not stop when one of these changes version, unless its
licence changes too: look at its files again when you update it.

`THIRD-PARTY-NOTICES.md` says where the source of each MPL-2.0 library is, by its exact version. No check
compares it with the lock file: change the address when you update one.

`llama-server` holds a web page, which Cortex does not serve, and the list names the npm packages in it. With
another llama.cpp, build `ui/apps/chat` at that tag as its `ui-build.yml` does, compare the result with the
page in `libllama-server-impl.so`, and take the packages from the modules the bundler puts in each file. Its
lock file names more than the page has. The styles and what a package carries inside it need a look of their own.

The AppImage also brings libraries of Debian. `scripts/appimage-licences.sh` puts in it the copyright file of
every Debian package that a file of it comes from, in `usr/share/doc/<package>/`, and the licence texts that
these point to, in `usr/share/common-licenses/`. It asks Debian's own database who owns each file, and stops
the build when a file has no owner or a package has no copyright file.

## Dependency advisories we cannot fix yet

Check this list before a release, and remove a row once its alert closes. The workflow "Dependencies"
compares the locked versions with the published advisories every Monday, and fails on one that is not
here. Its own list is `src-tauri/.cargo/audit.toml`: change both together.

| Advisory | Package | Status | Revisit when |
| --- | --- | --- | --- |
| [GHSA-wrw7-89jp-8q8g](https://github.com/advisories/GHSA-wrw7-89jp-8q8g) | `glib` 0.18 (fixed in 0.20) | Comes with Tauri's GTK 3 bindings, which require 0.18. Neither Cortex nor those dependencies use the affected iterator. | Tauri moves to bindings that use `glib` 0.20 or later. |
| [GHSA-9hj8-73fh-9963](https://github.com/advisories/GHSA-9hj8-73fh-9963), [GHSA-hjqx-j4rw-g7xv](https://github.com/advisories/GHSA-hjqx-j4rw-g7xv), [GHSA-8hxf-qr8p-62x4](https://github.com/advisories/GHSA-8hxf-qr8p-62x4), [GHSA-q7v9-x93c-xqv3](https://github.com/advisories/GHSA-q7v9-x93c-xqv3), [GHSA-m665-v7pm-7grj](https://github.com/advisories/GHSA-m665-v7pm-7grj), [RUSTSEC-2026-0367](https://rustsec.org/advisories/RUSTSEC-2026-0367.html), [RUSTSEC-2026-0368](https://rustsec.org/advisories/RUSTSEC-2026-0368.html), [RUSTSEC-2026-0369](https://rustsec.org/advisories/RUSTSEC-2026-0369.html) | `zip` 8.6 (fixed in 9.0.5) | `docx-rs` 0.4.22 requires `zip` 8 and Cortex uses it only to write Word files. Cortex reads archives with its own `zip` 9.9. | A `docx-rs` release accepts `zip` 9.0.5 or later. Do not call `docx_rs::read_docx` before then (`scripts/dependency-advisories.test.mjs` checks this). |
| [RUSTSEC-2026-0724](https://rustsec.org/advisories/RUSTSEC-2026-0724.html), [RUSTSEC-2026-0740](https://rustsec.org/advisories/RUSTSEC-2026-0740.html), [RUSTSEC-2026-0741](https://rustsec.org/advisories/RUSTSEC-2026-0741.html) | `zbus` 4.4 and its `zvariant` 4.2 (fixed in 5.19.2 and 5.15.2) | Only named in `Cargo.lock`, by an optional part of `keyring` that Cortex does not turn on: `cargo tree --target all --all-features -i zbus@4.4.0` finds nothing. What Cortex builds uses 5.19.2. | `keyring` drops it, or Cortex turns on one of its `async-secret-service` features. |
