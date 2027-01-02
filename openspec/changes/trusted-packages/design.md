## Context

- `cortex-machines::task_shell` builds the bubblewrap and Podman command lines. Neither has a network by default, and both mount one cache at `/cache` for Cargo, npm, pip, uv and Go.
- `src-tauri/src/chat/models/egress.rs` is the one gate for connections, with a closed `Purpose`.
- `src-tauri/src/chat/toolkit/canvas/frames.rs` serves the libraries built in for apps.
- `docs/armazem-de-bibliotecas.md` compares twelve options. This design records the decisions and marks what the trial of 30 December **[tried]**. The trial used a throwaway Python script, bubblewrap with the app's isolation flags, npm 10.9.9, uv 0.11.26, pip 26.3.1 and cargo 1.100.1. Everything else here is still to be proved.

## Goals / Non-Goals

**Goals:** isolated work can use packages without a network; one stored copy of each download; no question in the normal case; a person who is not technical can see whether anything needs them.

**Non-Goals:** proving that a package is safe; replacing the isolation; what the proposal lists as out of scope.

## Decisions

### D1. Build a small store in Rust

| | Embed git-pkgs/proxy | Embed NORA | Build it |
|---|---|---|---|
| Cooldown | Hides young versions **[tried]** | Lists them, then refuses, so `npm install` and `cargo` fail **[tried]** | Hides them **[tried]** |
| Rules by project and lockfile | No | No | Yes |
| Asking a person | No | No | Yes |
| Privado and the activity log | A second way out, outside the gate | Same | The one gate |
| Address in npm's lockfile | The store's own **[tried]** | The store's own, by its configuration | The official one **[tried]** |
| Malicious versions | A deny list we would write | A deny list we would write | A local list |
| Added size | 19.5 MB compressed | 31.7 MB | Small; measured in package 3 |
| Cost | Another program to follow and update | Same, with 14 security advisories so far | Three registry formats and a security-sensitive part to maintain |

Either program would still need the rules, the questions, the list and the page, which are most of the work.

**What would change this:** needing five or more languages soon; the three registries changing format several times a year; or git-pkgs/proxy accepting a policy for each request, official addresses and a Unix socket. The store takes its upstream as a parameter, so a proxy can go behind it without changing the rules.

### D2. One socket is the only way out

The network namespace stays empty. The app listens on a Unix socket made for that one command and mounts it, with the helper and the certificate, in `/run/cortex-packages/`. Because each command has its own, the store knows which project asks without trusting anything the command says.

Package tools do not speak HTTP over a Unix socket. A small static helper, mounted read-only, starts inside the isolation, listens on `127.0.0.1` in that namespace, passes bytes to the socket and then runs the command. **[tried]** with a script in its place, for npm, pip, uv and cargo. The command can stop the helper, which only takes the store away from itself.

- **bubblewrap:** `--ro-bind` of the helper, `--bind` of the socket.
- **Podman with SELinux:** a container could not connect until the socket was created with the `container_t` label (`/proc/thread-self/attr/sockcreate`) and its file relabelled. Then it worked with confinement on **[tried]**. For a person's own folder the container already runs with `label=disable`, which also works **[tried]**.
- **The label:** `system_u:system_r:container_t:s0` on the socket when it is made and `container_file_t` on its file. With only the file relabelled the connection is reset **[tried]**. From a toolbox a container connects without it too, so a test reads the label itself.
- **Path length:** a socket's path stops at 108 bytes, so it lives in the runtime folder, not under the project.
- **Network on:** a container with a network is given no way to the store. The store as its proxy would close every other site to it, and its tools reach the registries by themselves. The page says that such packages were not checked on entry.
- **The names go at once.** The helper connects before the command starts, and the app then deletes the socket's folder. The mount stays, so the command goes on using it, and nobody else finds it, also when the app is killed. A folder whose app was killed before that is removed when the next command starts.
- **No way:** when the socket cannot be made, or the helper does not come to it, the command runs all the same, and the assistant is told once in that folder that packages cannot be fetched.
- **One command, many requests:** each request on a connection is judged by itself. A host other than the one connected to, a body or a second `Host` is refused, and after a body the connection closes. A command has 64 connections, and limits of time and size; its slow or silent ones hold up no other command. The helper also passes on 64 at a time, and the others wait in its listener's queue, so a flood takes no threads without end.

The keeper that ends a command also closes its socket.

**The helper in the packages.** The packages do not carry it until the store is turned on (4.8), as nothing in a release build would start it. It is a second program of the crate, `cortex-package-relay`, linked with `-C target-feature=+crt-static`. That needs no new target and no new toolchain: the pinned compiler and the `libc.a` that `build-essential` already brings to the release runners made one on Ubuntu 22.04, and it ran in bubblewrap and in a container **[tried]**. One more step (`scripts/build-package-relay.sh`) builds it before the app, and it will travel as `package-list.gz` does, as a resource. It is named in a file of its own, `tauri.relay.conf.json`, because `tauri.packages.conf.json` is also used on macOS and Windows, where there is no helper:

| Package | Where the helper will be |
|---|---|
| deb, rpm | `/usr/lib/cortex/` |
| AppImage | the same folder inside its image |
| Flatpak | taken from the deb. Nothing isolates commands there yet, so it waits for V1.3F |
| macOS, Windows | none: commands are isolated on Linux only |

The app copies it beside the socket of each command and mounts the copy, because an AppImage's own folder cannot be relabelled for SELinux. It has 1.4 MB, 0.6 MB compressed. The step fails when the helper is not static. A build from source without it runs commands as if the store were off.

### D3. The tools keep the official addresses

The helper is given to the tools as `HTTPS_PROXY`. The store answers `CONNECT` for a fixed list of hosts (`registry.npmjs.org`, `pypi.org`, `files.pythonhosted.org`, `index.crates.io`, `static.crates.io`) and refuses every other. It ends TLS itself, with a certificate for those names from an authority made at each start of the app.

- The authority's key stays in the app's memory. Its public certificate is mounted in the isolation and named in `NODE_EXTRA_CA_CERTS`, `SSL_CERT_FILE`, `PIP_CERT` and `CARGO_HTTP_CAINFO`. It is never added to the system or to a person's settings.
- Lockfiles then hold the official addresses, so the project works for people without Cortex **[tried]** for npm, uv and cargo.

The authority may sign only for the five hosts and names below them (a name constraint) and signs one certificate. Its key is then dropped, so nothing in the app can sign another. `rcgen` makes both, with the cryptography the app already has.

The alternative is to give each tool the store as its registry. It needs no certificate, but npm wrote the local address into `package-lock.json` **[tried]**. It remains the fallback for a tool that ignores the proxy. A tool that ignores both has no network and fails; nothing leaks.

### D4. The store asks its own questions

The command's request is never forwarded. The store reads an ecosystem, a name and a version from it, checks them against that registry's grammar, and makes a new `GET` with fixed headers. Queries, bodies, cookies, credentials and other methods are refused. So is `HEAD`, until the live check of 3.10 shows a tool that needs it. A file is fetched only at an address that the registry's own metadata announced, and only from the listed hosts, also after a redirect.

Every fetch asks the egress gate with `Purpose::Packages`. Answers have limits of size and time.

`request::asked` reads a request and `request::Fetch` is what the store then asks for, made only from what was understood. npm's short metadata has no times, so the store always asks for the whole one. Old kinds of Python files (`.exe`, `.egg`) and versions that PEP 440 does not know are not served. A tool only says that it did not find such a version, so when a command fails its result names those versions and says why (`Answer::only_old_files`).

**Time.** 12 seconds to connect, 30 for the first bytes and for each silence after them, 5 minutes for all of an answer about a package and 30 for all of a file. It ends when the command's way closes. The time is looked at before each part, and not only while the store waits: parts without end that are always there would otherwise never reach a limit, nor let anything else go on. A registry may send on three times, and only to the same package or the same file. The size counts after unpacking.

**Other registries and keys.** Only the public packages of the three registries are served. The store reads no settings of npm, pip, uv or Cargo, neither the person's nor the project's: the tools read the project's own inside the isolation.

- *A project that names another registry:* its tool asks for that host and is refused. The command's result names the host and says that Cortex does not serve it.
- *A key or password that a tool sends* is dropped. It goes to no registry, and no part of it is written to a log, an error or the activity log. The result says only that one was sent. A test sends one in each form that the tools use and looks for it in the log and in every file of the store.

Private registries are later work (`package-private-registries`).

### D5. What is kept, and what is shared

```
<app cache>/packages/files/sha256/<hash>      the package as published, mode 0444; its time is its last use
<app cache>/packages/first/<key>.json         the SHA-256 that a published file had the first time
<app cache>/packages/incoming/                files on their way in; what a crash left goes after a day
<app cache>/packages/meta/…                   registry answers, for offline use
<app cache>/task-shell/projects/<key>/…       a project's own tool caches and build output
<app data>/packages/…                         choices, inventory, alerts (format `packages`, v1)
```

- **Files are content-addressed.** They are written to a temporary name, checked and renamed. Each is hashed again when it is served. A damaged one is not served, and the same file fetched again takes its place. It is not removed when it is found, because another command may have just put the good one there.
- **Registry answers are kept as they came**, in `meta/`, by the fetching part (3.3), with when they came. They are read and filtered again each time, so a new report also counts offline.
  - *Used again for 10 minutes.* A tool asks for the same package several times in one install, and the assistant repeats commands. PyPI and crates.io say themselves that their answers hold for 10 minutes, and npm for 5 (looked up on 1 January 2027). Every rule and the present list are applied at each use, so a kept answer never lets in what the same answer would not if it had just come. What can be late by 10 minutes is the registry's own word: a new version, or one that was withdrawn.
  - *A version that the kept answer lacks* is asked for at once, and at most once a minute for a package, so that a version that does not exist does not make the registry be asked each time.
  - *At most 1 GB, the oldest first.* It counts within the 5 GB of the whole store (D12) and leaves four fifths for the packages, which are what an install without a network needs. They are kept compressed: three small packages took 7 to 10 KB each, and the largest answers of npm have some 80 MB before that.
  - *With Privado on, for a chat with confidential content, or when a registry cannot be reached,* an answer of any age is used. The tools are shown only versions whose file is stored, and the command's result says why and how old the oldest answer used is. A registry that could not be reached is tried again after a minute. One that answers with an error is not taken for one that cannot be reached.
  - *One function chooses* between the registry, the kept answer and what is stored, from plain facts (`choice.rs`).
- **With encryption on** (`other-programs-files-stay-readable`) each of the store's files is of one of these kinds:

  | What | Where | With encryption on | A plain copy put there later |
  |---|---|---|---|
  | The newer list of reports | `<app data>/chat/packages/list.gz` | Encrypted | Waits for the person. Until then the app's own list is used, and with neither the store does not start |
  | What a person allowed, and when the list was updated | `<app data>/chat/packages/state.json` | Encrypted. Nothing writes it before 4.5 | Waits for the person, and is neither used nor written over |
  | Package files, the record of the first time, registries' answers | `<app cache>/packages/` | Plain, as it is outside the data folder | Nobody is asked. A package file is hashed each time, and every rule is applied to an answer again. Who can write there can change a record or an answer, as before |
  | The projects' caches and build output | `<app cache>/task-shell/projects/` | Plain: the tools read them | Nobody is asked |
  | The socket, the certificate and the helper of a command | The runtime folder, until the command's first connection | Plain: the tools read them | Nobody is asked |
  | The rules, the counts of names and of space, the questions, the certificate's key | In memory only | In no file | There is none |

  The store has no lock file: it locks folders of the cache and the runtime folder, and writes nothing in them for it. The caches say which packages a person uses, also with encryption on, and the text in Settings that lists what stays plain does not name them yet. That has to be said before the store is turned on (4.7).
- **The store's folder is never mounted in an isolated command**, not even read-only. Commands receive bytes through the socket, so no command can change what another project gets.
- **A project's key is its repository**, so the tasks of one repository share caches and those of two do not. A chat with a folder uses that folder's key, which is the same one when the folder is the repository's main checkout.
- **How the key is made.** It is a hash of the folder's real path and of what tells it from a later folder of that name (its number and when it was made). A linked worktree has the key of its main checkout, only when the two name each other in Git's own files, which a command cannot write in another repository. A submodule, a repository inside another and a folder inside a repository each have their own. Nothing a command says takes part. A renamed or moved folder starts with an empty cache. A limit: the main checkout is found by the folder's name, so a worktree replaced by one of another repository, in the same moment in which its key is made, gets the key of that one. Where the file system keeps no such numbers (a USB stick), only the path counts.
- **One folder for each kind of isolation**, `container` and `bubblewrap`: what was built with the computer's libraries may not start with those of an image.
- **A folder that holds Cortex's caches, or is inside them, has no isolated commands**, as its commands could write those of every project.
- **Compiled output is never shared between projects.** It depends on features, flags, target and toolchain, and it is made by code that ran.

A download is kept once, but each project has its own unpacked copy. To save that space later, the app could unpack each package once and let projects clone it. Trial with 4,000 files: hard links and reflinks used no more space, copies used 33 MB. Writing through a hard link changed the original, even one that had been read-only, because the owner can change the mode back. Writing to a reflink or a copy did not. So hard links are ruled out. Reflinks work from a read-only mount to a writable one on Btrfs **[tried]**, and other file systems need copies. This comes after v1, once the space it saves is measured.

**The present cache.** The folder and the Podman volume shared by all tasks stop being mounted. Nothing is imported, because no record says where its content came from. Packages are downloaded again when needed, and the old folder and volume are removed when the app starts:

- not while another Cortex is open, which may be an older one that still uses them, nor while a command that was given the folder runs. The next start tries again;
- the folder is renamed first and looked at again, so no command can begin to use it while it is removed;
- Podman itself refuses to remove a volume that a container has, and is never told to force it;
- a failure is only logged;
- one limit is left: Podman has no step that looks and removes at once, so an older Cortex that starts in the instant between the look for another one and the removal can find the volume gone. It makes a new, empty one, and packages are downloaded again;
- a profile that is new, or whose cache folder is there and empty, leaves the volume. Its folder gets its name only with the mark that says so already in it, so a crash between the two does not make it look like one from before. Podman has one volume for all profiles, so a trial with another profile must not remove the person's. `podman volume rm cortex-task-cache` removes it by hand.

**Space, until the page of V1.12.** Each project now has its own downloads, and nothing in the app shows how much they take. So a cache that no command used for 90 days (D12) is removed when the app starts. Its time is that of the last command that started, commands end with the app, and none starts while caches are being chosen for removal. While another Cortex is open none is removed, as a command of that one can have run for longer. What an archived task built goes at once, now for containers too, and only from the caches of its own repository, found by the path in `folder` (below): a task of another repository can have the same folder names. A limit: another repository put later at the same path is taken for the first one, and can lose build output, which is made again. Before Linux 5.6 folders are opened by name, so there the clean-up also changes a folder's mode by name, and a link put in its place at that moment would be followed. Each cache has a file, `folder`, that says which project it is of, so a person can look in `<app cache>/task-shell/projects/` and delete any of them when no command runs.

### D6. Checksums

| Registry | Announced | Publication time |
|---|---|---|
| npm | `dist.integrity` (sha512), or `shasum` (sha1) in old packages | `time` in the full metadata |
| PyPI | sha256 in the Simple JSON, also for the separate metadata file | `upload-time` |
| crates.io | `cksum` (sha256) in the index | `pubtime` in the index |

The store records its own sha256 at the first download. If a registry later announces other bytes for the same version, the store refuses them and shows an alert. A record that is damaged counts as none: whoever can damage it can also delete it, and refusing the package for ever would help nobody. A package that has only sha1 is accepted and marked in advanced options.

A registry's entry with no checksum that is understood, or with an address the store does not serve, is left out of what the tools see. npm's `latest`, when its version is left out, goes back to the newest version before it that is no pre-release and not deprecated. If all of those are deprecated, it is the newest of them. If there is none, the answer has no `latest`. It never goes on to a later version, which its author did not choose as `latest`. When `latest` itself cannot be read, the answer has none, as nobody knows what comes before it.

A checksum shows that the file is what the registry announced. It says nothing about who published it. Signatures and provenance are later work.

### D7. The rules

In this order, for a project and a version:

1. **Reported as malicious (`MAL-`), and the report not withdrawn:** refused. There is no button to allow it.
2. **Bytes differ from the checksum:** refused.
3. **In the project's committed lockfile, with the same checksum where the lockfile has one:** allowed, even when young, and marked "recent".
4. **The package itself is new** (first version under 30 days ago): a person is asked.
5. **The version is younger than 7 days:** left out of the answer, so the tool picks the previous one. A person is asked when nothing of the package can be shown, or when a tool asks for the file of that version.
6. **Otherwise:** allowed.

A report of malicious code whose versions cannot be understood counts for every version of that package in rule 1, and the refusal says that the report could not be read. So does one that is understood when the version asked for is not. What makes it such a report is its kind, or its `MAL-` name where the kind cannot be read. Only a part that is understood and is about the version says more: that the version is malicious.

One exact version in no order (`=v_05`) is the same as the same text. Any other text is not known: PyPI takes several spellings as one version, and an old name can have another form in its file. On 31 December 2026 one report of 238,573 had such a part, and none a range that could not be read. For a known vulnerability such a name says nothing of the other versions, as before, so the page does not fill with doubts. It does say when a report of malicious code could not be read, also beside another report.

A known vulnerability does not block, also when it is already used in attacks. Blocking would often leave no version to use, and many do not affect the project. It is shown, with the version that corrects it.

**One function.** `rules::decide` gets what is known as facts, the time among them, and gives one answer: refused, allowed (and whether it is recent), a person is asked (and why), or left out for now. It reads no file, clock or network. Until the store is on, nothing of this is shown to a person.

**When a package is new.** Its age is that of its oldest version with a known time, so one version without a time does not make an old package new. With no known time at all it counts as new.

**Lockfiles.** Rule 3 reads the lockfile from the last commit of the main checkout, never from the task's working copy, which the assistant can edit. An entry that the assistant added is a new choice and follows the other rules. In the trial `npm ci` asked for the file directly, without its metadata, so for an unknown address the store looks up the metadata itself before deciding. For `cargo`, the versions of the lockfile are also listed.

The checksum in the lockfile has to be one that the registry announces now. When it is of another kind (the SHA-1 of an old lockfile beside today's SHA-512) or is not understood, the version follows the other rules. One that is there as something else than text, or is longer than 512 bytes, is not understood, which is not the same as having none. The longest found in real lockfiles has 191. Yarn 2 and later write only the checksum of an archive they make themselves, so there the version alone counts. A lockfile that is a link, or that cannot be read, gives nothing. So does a linked worktree when its main checkout and it do not name each other: its own branch is one that the assistant writes. A limit that comes with it: a submodule, or a checkout whose Git folder is elsewhere, also has a file as its `.git`, so it gives nothing here and its versions follow the other rules.

**Names like those of widely used packages are not asked about.** It was measured on 1 January 2027 with limits fixed before: one edit from the 5,000 most used, not among the 15,000 most used, first published less than a year ago. It asked about 1 of 18,754 names in 52 public lockfiles, so it was seldom wrong, but it added little. The list already refuses all 1,510 malicious packages with such a name. Of the 621 whose first day is known, the question about packages under 30 days old would have come on that day for every one, and 90 stayed unreported for longer than that, 66 of them from one campaign. So no list of widely used names is made or shipped.

**A correction still waiting.** When a version under 7 days corrects a known vulnerability of the version in use, the package's page offers to use it now, for that project.

**An unknown time.** A missing or unreadable publication time counts as young, for crates.io too. All 869 versions of five widely used crates (`itoa`, `serde`, `rand`, `libc` and `tokio`) had their time in the index on 1 January 2027. The `Last-Modified` of a crate's file is not looked up: that would request the file of a version that may not be let in. If an old crate has no time, its versions are left out, except those in the project's committed lockfile. With no time at all the whole crate counts as new. The command's result then says that the time of publication is not known, and no day on which the wait ends, and that a person has to allow it. Once there are cards (4.5), the person is offered that version with the same words.

**In the store.** `decide` is asked for each version that a tool is shown and for each file that it gets, with the facts of the command's own project. It is asked again at each use of a kept or stored answer, also with Privado on. What is stored is shared, and what was decided is not: a version that one project has in its lockfile waits in another.

- *Facts.* The lockfile is read once for each command, from the last commit of the main checkout, when the first package is asked for. Git is not let fetch for it: in a partial clone a lockfile that is not on this computer gives nothing.
- *A question is a value of its own:* the project, the package, the version and why, with the day on which a wait ends. Until the cards exist (4.5) it is a refusal, whose sentence says that a person has to allow it and that this cannot be done yet.
- *Asked at once:* when nothing of a package can be shown, and when a tool asks for the file of a version that waits or of a new package.
- *After a command that failed:* the request of a tool does not say which range it looks for, so the store does not know that only a waiting version fitted (D17 finds it out for the card). It knows that the command failed and which versions it left out. For each package it keeps the newest one left out as a question, a pre-release only when nothing else was left out. The result names them, and does not say that waiting was the cause, as a command can fail for another reason. The cards offer them after the command, which is not held up. A command that ended well hears nothing of them.

**Asking.** The request is refused, and one card asks when the command has ended (D17). The answer applies to the next try. A run with nobody to answer is refused and says why. "Use in this project" allows one version in one project. All choices are listed and can be taken back.

The first use of the store ever asks once whether Cortex may fetch packages. Until a yes, only stored packages are served.

### D8. Names as a way out

A command could send data by choosing which names to ask for. Registries see the names, and anyone can publish packages and watch their public download counts. The limits, for each project:

- Names that come from the metadata of a package already given, or from the committed lockfile, are free. A large install needs hundreds.
- Other names are new roots: 140 a day, then a person is asked. It was 30 before the measure below.
- Names that do not exist: 5 in a run. Then only stored packages are served until the run ends, and the result tells the assistant to check the name instead of trying variants.
- After a chat has read confidential content, only stored packages are served, as other outside calls are refused then (`docs/network.md`).

This makes sending data through names slow and, once there is something that shows it, visible. It does not stop it.

**How much fits in a day,** for one project:

| What is chosen | For each name | At 140 names |
|---|---|---|
| A name that exists, among the 4.3 million of npm (PyPI has 0.98 million, crates.io 0.43 million) | 22 bits | about 390 bytes |
| A name that does not exist, of up to 214 characters | up to 160 bytes | up to 22 KB, which only the registry sees |

At 30 names the first would be about 80 bytes. So a short secret fits at either number: a key of 32 bytes takes 12 names that exist, or one that does not. The 5 missing names are for each command, so over a day only the 140 limit them. The figures are for the names that are counted: names that a package brings are not, nor is which version is chosen, and each project has a count of its own.

What shows it to a person is the question of part C (4.5) and the record of what was asked (3.9). Until both exist, only the result of a command says something, and only when a limit was reached.

Part C looks at 140 again, once there is a question to ask: a lower number may do when answering takes one click. It also looks at a limit of a day for names that do not exist.

**How they are counted.** A name counts when a request about it is to leave this computer, so a kept answer costs nothing. Names brought by a package are the dependencies of the versions that were shown (npm, crates.io) and those in the separate metadata of a file that was served (PyPI, whose index has none). A run is one command. A day is the last 24 hours, kept in memory: starting the app again begins a new count, which no command can do. A name that does not exist counts as both.

**How the numbers are checked.** Fixed here before anything was measured:

- *The projects:* of the sample of public applications chosen by a rule on 31 December 2026 for D7, the first four of npm, three of Python and three of Rust, by different authors.
- *With the lockfile committed* no project may be asked about, nor stopped by missing names.
- *Without it,* as when a project is begun in one day, at most two of the ten may pass 30. If more do, the limit becomes the next multiple of ten that eight of them stay within.

**What was measured,** from the ten lockfiles, without asking a registry. New names are the project's own dependencies, those for development among them, and any that none of its packages brings:

| Project | Packages by name | New names without the lockfile |
|---|---|---|
| npm, 01men/ybkkasi | 43 | 3 |
| npm, miroslavpejic85/mirotalkwebrtc | 270 | 22 |
| PyPI, adamghill/django-new | 79 | 23 |
| PyPI, ClickHouse/loom | 168 | 78 |
| PyPI, letsrevel/revel-backend | 314 | 92 |
| crates.io, boxd-sh/virtax | 503 | 94 |
| npm, permacommons/lib.reviews | 622 | 115 |
| crates.io, generalbots/generalbots | 860 | 140 |
| crates.io, alplabai/signex | 839 | 198 |
| npm, tryoutlayr/outlayr | 2,348 | 231 |

Seven pass 30, so by the rule above the limit is 140. With the lockfile committed every name of the ten is in it, so none is counted. The measure does not show which names a tool tries and does not install. More names a day leave more room in the channel of this section; the 5 missing names of a command stay as they were.

### D9. Install scripts

npm's scripts are off (`npm_config_ignore_scripts`), and the result lists the packages that have one. The assistant can run them for named packages, in the same isolation. `setup.py` and `build.rs` cannot be separated from many installs and run in the isolation, with no network but the store. pip and uv are given built packages first.

Turning scripts off removes code that runs on installation. It does not remove the package's own code, which runs when the project uses it. The real limit is the isolation. ▶ Executar, Testes and the Terminal panel run on this computer with the person's access, and the page says so.

### D10. The list of reports

An API that answers "is this package safe?" would learn what a person uses. So the list is local, from OSV's public files for npm, PyPI and crates.io. Measured on 30 December 2026: 270 MB to download, 238,542 malicious records, 27 MB as a compact database, about 2.4 MB compressed. That was the malicious records alone, without their words.

- **In the app:** each release carries the compact list, so watching works before any connection. `scripts/build-package-list.py` makes it, and `THIRD-PARTY-NOTICES.md` names the sources and their licences. One job of the release makes it once, with vulnerabilities (3.5 MB), and every package of that release carries the same file. If OSV's files cannot be fetched, or give a list far too short, the job takes the one of the last release and says so. The list is never committed.
- **Updates:** see D18, which replaces this and the next point. First it was thought that each app would do it: `modified_id.csv` is sorted by date, so the app reads only its start and fetches the records changed since last time. The three had 580 in the week measured, which included Christmas. Everyone fetches the same records, so the request says nothing about the person.
- **After a long gap** (more than 30 days or 5,000 records) the app offers the full download and says its size.
- **Until D18 is built the list changes only with a new release of Cortex.** A package reported after that is not refused, unless another rule stops it. The page says how old the list is.
- **When:** once a day while the app is open, only after the person allowed the store or pressed "Update the list". It uses `Purpose::PackageReports`. Privado stops it, and the page shows the list's age.

Version ranges are compared with each ecosystem's own rules. A record that cannot be understood counts as "not known", never as "fine".

**The format** is text, one line for each package with its reports, sorted by name and compressed with gzip. The script's first lines describe it.

- *Text and not a database.* A database took 27 MB on disk for the malicious records alone. This is one file, the same for the same input, that `zcat` and `grep` can read, and that is searched in memory without an index. It takes 14 MB of memory while a report is made.
- *Gzip.* The app and Python both have it already. The measured gain of the others is about 1 MB, for one more dependency.
- *Ranges stay ranges.* OSV also lists each affected version of Python packages, 1.4 million in all. Only those outside every range are kept. The others would be repeated, and a list of versions says nothing of one published later.
- *What the script does not understand is marked `?`*, and the app says "not known" for that report. On 31 December that was 55 of 264,332 reports: they name only commits, no versions at all, or versions that follow no rule of Python's. It is kept even where another database understood the same thing: for `torch` that means "not known" beside what is known, at every version.
- *Words.* A malicious record has none, because all say the same. The others keep at most 160 characters. They are in English, from the report.
- *One thing reported by two databases* names both, so the app shows it once.
- *Withdrawn records* are left out. A later update may mark one with `W`.
- *Already used in attacks.* The script fetches one public file of ENISA's EUVD, `/api/kev/dump`, which also has the entries of CISA's list, and joins it by CVE. A report then says which of the two lists has it. Only the CVE and the source are used. On 31 December 2026 the file had 1,920 entries, and 128 reports in 88 packages matched, by 43 CVEs: 40 only from CISA, 2 from both and 1 only from ENISA.
- *Without that file* the list is made all the same, without the marks. Its first line and the script both say so. The file is fetched whole when a list is made, never for a project or a package.
- *Layout 2* has these marks. No release carried layout 1, so nothing reads it any more.

Measured on 31 December 2026, with the records of that day:

| | Packages | Reports | Text | gzip | zstd 19 | xz |
|---|---|---|---|---|---|---|
| With vulnerabilities | 245,468 | 264,332 | 14.2 MB | **3.5 MB** | 2.7 MB | 2.5 MB |
| Malicious only | 238,566 | 238,567 | 10.2 MB | 2.3 MB | 1.9 MB | 1.7 MB |

An AppImage cannot compress it again, so it grows by the size of the file. Vulnerabilities cost 1.2 MB, and without them the page could not say which version corrects what a project uses.

**Compared with OSV's own answer** on 31 December (`scripts/compare-package-list.py`, by hand): 1,133 packages at 1,801 versions, from widely used packages at the versions where a report begins or ends, reported packages picked by chance, and two public lockfiles. 666 of them had a report. 1,799 answers were the same. The two others are meant to differ:

- `torch 2.6.0+cu124`, a version made locally. Here it is held as 2.6.0, as PEP 440 says for ranges. OSV puts it after 2.6.0 and leaves out three reports up to 2.6.0.
- `transformers v4.49.0-SmolVLM-2`, which is no Python version. OSV guesses an order; here it is "not known".

### D11. A stored version is reported later

After each update every stored file and every project's inventory is compared again, on this computer.

1. The file is no longer served to any project.
2. Hoje shows an alert with the package, the projects and since when.
3. The page says what is known: only stored, installed in a project, or in a project that also ran on this computer. It never says that the computer is infected or clean.
4. The main action opens a Code task that replaces the version. The person reviews the changes as in any task. If the project ran on this computer, the advice includes changing the passwords and keys that it could read.
5. Nothing is deleted from a project without a yes. A withdrawn report clears the alert and says so.

### D12. Space, Privado and the activity log

- **Space:** 5 GB by default. What no project's lockfile has used for 90 days goes first. When only packages in use are left, the app asks before removing any.
- **Privado and no internet:** stored metadata and files are served, and versions are chosen among those stored **[tried]**. What is missing fails with a sentence that names it and says why.
- **Activity log:** one entry for each command: registry, project, how many, and the names on opening it. For a temporary chat it shows no names or project. Refusals and answers to cards are entries too.

### D13. What must fit the cloud

`cortex-packages` has no network, window or clock of its own, so a hosted Cortex can run the same rules for each workspace. For its shared cache of public packages, git-pkgs/proxy with PostgreSQL and S3 is the present choice. It has no accounts for downloads, so only the rules in front of it may reach it. Dependably, which has separate organizations, is looked at again then.

- **May be shared, when a person turns sync on:** chosen rules and exceptions, and that person's own alerts, sealed as in `appwrite-shared-projects`.
- **Same for everyone:** the public list, and public packages by checksum.
- **Never crosses workspaces:** inventories, requests, activity, tokens, private packages, and whether someone else already asked for a package.

Appwrite holds accounts and sealed rows. It is not the package registry.

### D14. The page

The app already uses "Biblioteca" for a person's documents, so the interface says "Code packages" ("Pacotes de código").

**Simple.** `pageHeader`, then one sentence of state, what needs the person, and the projects.

| State | What it says |
|---|---|
| Fine | "All good. 48 packages in 3 projects, compared with today's list." |
| Needs you | "One package needs you", with its card first |
| Old list | "The list is 12 days old", with Update; never the colour of "All good" |
| Not known | "2 projects could not be read", with why |
| Empty | When packages will appear here |
| Off | What allowing it does, with Allow |
| Private | "Private is on. Only stored packages are used." |

- **A project:** packages with something to say come first. The rest are one closed line ("45 with nothing to report"). Each says whether the project chose it or another package brought it.
- **A package:** one sentence on what it is, the version in each project, what is known against it in words, and one button with the next step. "…" has the rest.
- **Advanced:** report numbers with links, checksums, dates, the dependency tree, refusals and why, days to wait, exceptions, space and cleaning.

Each state has a word and an icon as well as a colour. Text from a registry is shown as plain text with `dir="auto"`, and never reaches a model as an instruction. Cards follow "A card that waits for an answer" in `docs/design-system.md`.

### D15. Layers

| Where | Layer | What |
|---|---|---|
| `src-tauri/crates/cortex-packages/` | crate | Names, versions, lockfiles, what a request asks for, metadata filters, the list, the rules, the files (in the folder it is given) |
| `src-tauri/crates/cortex-packages/src/bin/` | helper | The relay inside the isolation; static, no other dependency |
| `src-tauri/crates/cortex-machines/src/task_shell.rs` | crate | Mounts, variables, a project's cache |
| `src-tauri/src/chat/toolkit/packages/` | 1 | Sockets, certificate, fetching through the gate, updating the list |
| `src-tauri/src/chat/turn/` | 2 | The cards, as facts for `approval/decide.rs` |
| `src-tauri/src/chat/commands/packages_commands.rs` | 3 | What the window calls |
| `webview/pages/app/pages/packages*.ts` | window | The page, with its model apart |

**Limits of the page.** A repository can come from a stranger, so what the report keeps is bounded. Where a limit is reached, the page says that not everything was looked at, and never that all is good.

| What | Limit |
|---|---|
| Files and folders looked at in a repository | 200,000, by name; one in a path longer than 256 bytes counts as several |
| Folders inside folders | 12 |
| Files of packages read in a repository | the first 500 by path |
| One lockfile | 16 MiB, 50,000 packages, 1,500,000 values |
| A project's own folder in `package-lock.json` | 32 levels, 1,024 bytes |
| Checksums that old `Cargo.lock` and `poetry.lock` layouts keep apart | 100,000,000 for packages times entries |
| One manifest (`package.json`, `pyproject.toml`, `Cargo.toml`) | 4 MiB, 1,500,000 values |
| One TOML file, of either kind | a cost of 3,000,000, counted over the text before it is read: 1 for each piece of it, 20 for one that can begin a table or a list |
| Different packages in a repository | 100,000 |
| Text kept from all repositories together | 256 MiB, by an estimate for each file |
| Reports and doubts of all repositories together | 100,000 |

The last two are spent in the order in which the repositories were added. A file over its limit is said to be too large to read, also beside a good lockfile. With these limits reading one file takes at most about 500 MB.

### D16. Conditions for fetching (3.3)

From the independent reading of 3.1 to 3.5 on 31 December 2026. What the decisions above already say is not repeated.

**Before 3.3 is merged**

1. **The project goes with each request.** Its key is made with the command's way to the store, from the folder the app opened, and travels with every fetch, rule and log entry. It is never read from what the command sends.
2. **A redirect stays with what was asked.** Metadata stays about the same package, and a file stays the one announced. Today only the host is checked. A `Location` with a query, a user name or another port is refused.
3. **The gate is asked for each request**, also for each redirect, immediately before it leaves. The store asks it before each call to what fetches, with the command's own pass: Privado, and what its chat was given. What fetches sends with a pass too, because it can wait before it sends.
4. **Time has limits** for connecting, for the first bytes, for silence and for the whole. Empty parts without end count as silence. A closed way ends its fetches.
5. **An error is an error.** A status other than 200, or a kind of content that was not asked for, never becomes "there is no such package", an empty list or an allowed version.
6. **`meta/` saves a request and proves nothing.** What is read from it goes through the same reading, rules and checksums. The time it was fetched is never the time of publication. One that is missing or damaged gives nothing. It is written whole or not at all, and has limits.
7. **Separate metadata of a Python file is announced only when its checksum is understood.** Today the tool is shown it and then refused.
8. **"Packages cannot be fetched" is said when it is so.** Today the helper's first connection counts as having come, before it listens for the tools.
9. **A folder of the store that others can read is corrected or refused.** Today only a new one gets its mode.
10. **A made-up registry proves it**, by recording what it was sent: methods, headers, nothing of the command's, redirects in circles, answers that are slow, too large or without end, a full disk, a restart, and two processes correcting one file.

All ten are met with 3.3 and 3.8. The made-up registry answers over HTTPS on this computer, and npm, pip, uv and Cargo install from it under bubblewrap.

**Before the store is on for everyone (V1.10, 4.8)**

11. **Limits over all commands**, for hashing and reading at the same time and for the disk that fetching may fill, and work that stops when its connection closes:

| Over all commands | Limit |
|---|---|
| Hashing, reading, filtering and writing at the same time | 4 |
| Answers over 4 MiB that are read and filtered at the same time | 4, and one for each command as before |
| Package files, those on their way in among them | 4 GiB, which with the 1 GiB of `meta/` is the 5 GB of D12 |
| Free space on the disk below which nothing is fetched | 1 GiB |

Until the space is managed (6.3) nothing is removed when the files reach their limit: nothing more is fetched, and the result says so. What is stored is still served. When a connection closes, its request to the registry ends, a file on its way in is removed, and hashing a stored file ends at the next block. Reading and filtering one answer about a package is not cut short: the JSON reader has no step at which to stop. It takes one of the four places until it is done, and an answer has at most 128 MiB.

**Left out of the reading's list, and why**

- *Package files made durable before the record of the first time:* a package that a power cut damages is found by its hash and fetched again. The record was already written to the disk before it got its name; its folder is now too.
- *Two different checksums of one crates.io version:* the first line of the index counts. A file that has the other is refused, so nothing enters that was not announced.
- *A package file changed on disk between the check and the read:* it is hashed and read through the same open file, and one who can write in the store's folder in between can change what is served. No isolated command sees that folder, so it takes a program that already runs as the person.
- *A body that was not read could be taken for a request:* the HTTP library closes the connection unless it read all of it, and a test sends seven forms of it.
- *Never using the system's proxy:* the app's other connections use it, and in some companies nothing else reaches the internet. TLS is still checked with the system's authorities.
- *A certificate that lasts a year:* it is made again at each start of the app.

### D17. Package protection: the name, the questions and the switch

**The name.** What a person or the assistant reads is "Package protection" ("Proteção de pacotes"). "The store" says nothing to a person, and could be taken for a shop. The name says what it does and does not promise that a package is safe, so no text says "safe packages". "Code packages" stays the name of the page. In the code it stays the store: renaming it there would change much and help nobody.

**One card for each command, after it.** A command collects its questions while it runs. When it has ended there is one card with all of them, and the command's result waits for the answer. After a yes the result tells the assistant to run the command again, and that the first run may already have changed something. Holding each request open instead would give one card for each package, and the tools stop waiting after a while. A command left running in the background has no card: its result says to run it in the ordinary way.

**What the card lists.** More is left out than a project needs:

| Ten public projects, without their lockfile, on 1 January 2027 | Packages with a version left out | Needed: nothing older fits | Cards, when the card lists what is needed | Cards, one package at a time |
|---|---|---|---|---|
| npm, miroslavpejic85/mirotalkwebrtc | 41 | 9 | 2 | up to 9 |
| npm, permacommons/lib.reviews | 55 | 2 | 1 | up to 2 |
| The other eight | 6 to 470 each | 0 | 0 | 0 |

Besides these, two projects pass the 140 new names (D8), one card each, and one of them, tryoutlayr/outlayr, has two packages under 30 days old, one card more. So no project has more than two, and with the lockfile committed none has any. This was worked out from lockfiles and dates of publication, not from installs. For 32 requirements of one Rust project the range was not known, and an older version was taken to fit.

The tools name only the first package that stops them. So the store finds out what is needed from what is asked for:

- *Where the ranges come from:* the project's own files (`package.json`, `pyproject.toml`, `requirements.txt`, `Cargo.toml`) as they are in the folder, and the dependencies of the versions that were shown. They only choose what the card lists, and let nothing in, so it does no harm that the assistant can edit them.
- *These files can come from anyone.* They are read only after a command that failed and had something left out, where they hold up no connection. Nothing is run to read them, and no link is followed. How many folders, files, bytes and values are read has a limit, and so has the work of comparing. What is over a limit or cannot be read is a range that is not understood.
- *Time and memory.* Finding and reading the files starts nothing new after one second, and comparing stops after another; the search and one file are not interrupted. Measured in a release build on one computer, with other work going on, with the largest files, 256 KB of output, 400,000 versions of Python and 200 ranges: at most 4.0 seconds for all of it together. With as many packages as the largest of the ten projects, comparing took a hundredth of a second. At most 400,000 versions are kept for a command: 22 MB when they are short, 67 MB when each has the 128 characters that a version may have. Looking takes up to 198 MB more for a moment. Past 400,000 only the name of a package is kept, and only the tool's word says that it is needed.
- *What is listed:* a package that was left out, where a range takes a version that waits and none that was shown. Of those the newest is offered. An early version of Python that was shown does not count as one that fits, as pip may take it and uv does not.
- *What is said of it* is no more than Cortex knows: that none of the versions that were shown fits, and that the command may have failed for another reason. The range can be of a package version that the tool would not have picked.
- *What the tool printed* can hold text of a package. It only chooses among the versions that this command was not shown, and nothing else of it is repeated.
- *A range is read as its tool reads it.* The tests compare with what npm, pip, uv, Poetry and Cargo took for 150 ranges. Four of npm and Poetry, which no project that was looked at has (`1.*.3`, `<*`, `01.2.0`, `>=1.*`), are not understood here, so a package could be missing from the card until its tool names it. In the other direction, `>=1.2, <2` counts whole, where npm passes over its first half, and what only Poetry writes (`^1.2`) is read in any file of Python: a package could be one too many.
- *A range that is not understood* counts only when the tool's own output names the package.
- *pip* stops at the first package, so several that wait are found one after the other. `uv pip install` asks about all at once (tried), so the result suggests it where pip failed for this and uv is there.

**An answer is for what was shown.** The card shows the project, and of each package the name, the version and why it asks. It lists at most 20 packages and says how many more there are; a yes does not let those in, and the next card asks about them. The answer belongs to that one card: another command or chat that asks for the same version at the same time has a card of its own, and an answer to one is never applied to the other. The two refusals are asked when the card is made and again when the answer is kept, so a version that is reported is never on a card, and one that is reported meanwhile is not kept. What is kept has the checksum too. Other bytes, another version or another project ask again. `decide` stays as it is: a version that a person allowed counts as one that the project already had (rule 3), which comes after the two refusals, so no yes lets in what is reported or changed. Nothing is kept when protection was turned off while the card waited, also when it is on again. A yes to more new names gives the project another 140 for that day, or another 20 of those that do not exist.

**What is checked for a card, and for how long.** Looking up what a card lists ends after 2 seconds, also inside a file that is being hashed, and when nobody waits for the card any more; what was not looked up by then counts among those that are not listed. Keeping a yes has 2 seconds of its own. A file of the store that is damaged, cannot be read or takes too long is not known to have changed, so a yes to it is kept. That lets in no bytes that were not checked, as they are checked each time that the file is served. A version with more than 1,000 files, which Python allows, is on no card, as a yes keeps the checksum of each: it stays refused.

**Where a yes is kept, and who can change it.** In `chat/packages/state.json`, in the folder of the app's settings. Commands in isolation do not see that folder, and the file tools refuse it. A command that a person lets run directly on this computer has that person's own access, this file included.

**Names on the card are text from others.** Names and versions of packages have only plain letters, or the store does not serve them. The name of a folder can have any: control and invisible characters and those that change the direction of a text are written out (`[U+200B]`), so that none hides a part of itself. Letters that look alike, as in two alphabets, still do: the card shows the whole folder, and a yes belongs to the folder and not to its name. Each name is kept apart from the direction of the sentence around it, and a long one is cut in the middle with the whole name within reach.

**The cards.**

| Asks about | What it says | Recommended |
|---|---|---|
| The first use ever | That the work needs code which others published, that Cortex fetches it from npm, PyPI and crates.io and checks it first, and that those sites see which packages are asked for | Allow |
| Versions that wait | For which project, each package with the day on which its wait ends, and that harmful versions are often found in their first days | Not now |
| A new package | The same list, with "published for the first time 12 days ago", or that nobody says when | Not now |
| Many new names | That the project asked today about many packages that none of its files name, and the last of them; when it is the limit of names that do not exist, that many of them do not | Not now |

They use the approval card and its states. "Always allow" is not offered. From a messenger the answer is given in the app, as the list is not in the message.

**Nobody to answer.** A run that pauses for approval waits as for its other cards. Any other is refused, and its result says which packages were left out and why.

**Settings.** A section "Package protection": the switch, what was allowed by project with a button to take each back, and, under advanced options, the checksum. Taking one back counts from the next request. Off, commands start as if there were no store, as today. One sentence says what that means: "While it is off, commands cannot fetch packages in isolation, and Cortex checks none of those that are installed in another way."

**What is kept** is in `state.json`, which nothing has written so far: the switch and when it last changed, and for each yes the project's key and folder, the package, the version, the checksum and when. A choice has the project's key and not a repository's id, as a chat's folder need not be one of the repositories.

**The limits of D8 again, now that asking is one click.** 140 stays. With 100, one project of the ten would have three cards, and 275 bytes a day would fit instead of 390. New is a limit for each project of 20 names a day that do not exist. Then a person is asked, and a yes gives another 20; with nobody to answer it is refused, with the reason. That takes the larger way out from 22 KB a day to about 3 KB for each yes. The ten projects together had two such names.

### D18. Updating the list every day

This replaces, in D10, that each app fetches the changed records from OSV. Here one file is the same for everyone, made once and signed, and an app can check it without trusting who delivers it.

**Making it.** A workflow runs once a day from `master`, in two jobs:

1. *Make*, without any secret: `scripts/build-package-list.py`, with read access only. It fails, and nothing is published, when OSV's files cannot be fetched, when there are fewer than 200,000 reports, or when there are fewer than nine tenths of those in the last list. It does not fall back to the list of a release, which would be older.
2. *Sign and publish*: gets the file of the first job, checks it again, signs it and uploads it. It runs no code but the repository's own script and `minisign` from Ubuntu's archive. Only this job can write to the releases.

Actions are pinned to a commit. No pull request or push starts it. The key is a secret of an environment that only `master` may use, so a run from another branch does not get it, and a fork has no secrets. GitHub stops scheduled workflows in a public repository after 60 days without activity; the age on the page then shows it.

**Publishing.** A release of its own, `package-list`, marked as a pre-release so that it never becomes the "latest" that the app's updater follows. The list has its date in its name and is uploaded first. The signature is the last to be replaced, and its signed comment says which file it is for, with the layout, the date and the size. So an app that looks in between finds the old pair or none, never a mixed one. The last seven lists stay.

**In the app.**

- It fetches the signature first, at most 4 KB. When the date in it is not newer than that of the present list, it stops there. Otherwise it fetches the list, at most 16 MB, and 128 MB unpacked.
- It keeps the list only when the signature is right, the layout is known, all of it is there, and its date is the signed one and newer than the present one. An older list with a good signature is refused. So is one dated more than a day ahead.
- The file is replaced whole or not at all. After any failure the present list stays, and the page says its age as today.
- *When:* once a day while the app is open and package protection is on, or when the person presses "Update the list". It asks the gate with `Purpose::PackageReports`; Private stops it. Every app asks for the same address, so the request says nothing of the person's packages. GitHub sees that a Cortex asked, as with the app's own updates.
- *Without a public key in the app* nothing of this runs, and the button is not there.

**After an update.** The store takes the new list at once. It already asks the list each time it serves a stored file, so one that is now reported is no longer served. The repositories are then compared again on this computer. Hoje shows one line when a version that a project uses is reported as harmful, with the way to the page. The page says what is known, as today. Known vulnerabilities appear on the page only.

**Without ENISA's file** the list is published without the marks of what is used in attacks: new reports of harmful packages matter more than the order of the others. The page then shows no such mark until the next list that has them.

**The key.** The owner makes it; it is not the release key, and no agent makes, sees or asks for it. Tests make one of their own.

- *Lost:* the owner makes another, and the next release of Cortex carries its public half. Until a person updates, the list they have stays and its age shows.
- *Stolen:* the secret is removed and replaced in the same way. A thief would also need to write to the project's releases to reach an app. What a false list can do is hide reports or block good packages; it cannot run anything. Versions of Cortex from before the change go on trusting the stolen key until they are updated.

**Size:** about 220 lines of Rust, 50 in the window and 90 for the workflow and its script, without tests: 360, and 380 at most. The line in Hoje is part of it.

### D19. Updates (part F)

Agreed in outline. No code of it is written before C, D, U and E are done.

**What a person sees,** on "Code packages", in each project: what its own packages could be updated to, in this order.

1. *Corrects something known.* Also for a package that another one brought.
2. *Small update:* the first number stays, or for 0.x the second one. For Python the first number, as its versions promise less, and the page says so.
3. *Large update, which may break things.*

The newest version that is at least 7 days old is offered. One that is reported is never offered. A younger one is named with the day on which its wait ends. When it corrects something known, it can be taken now with the person's yes (D7), which is kept as any other (D17).

**One button for one update, and one for all the small ones of a project.** Each opens the dialog of a Code task, as "Update it…" does today: `replacement()` writes the request, from names and versions that were checked, never from a registry's text. The task works in its own copy, installs through the protection, runs the project's tests and shows the result and the changes. Nothing is merged, committed to the person's branch or pushed. When the tests fail the task says so, and the project was never touched. A project without tests is told that nothing checked the update.

**Looking by itself,** once a day, is off until the person turns it on, for a reason that the switch says: "Asking npm, PyPI and crates.io for newer versions tells them which packages your projects use." A button looks once. Corrections need no request: the list on this computer names the version. It asks the gate with a `Purpose` of its own, has its row in `docs/network.md`, and does not ask with Private on or without internet. Answers go to `meta/` and are used again (D5). No file of the project is run to find updates.

**What it uses that exists:** the readers of lockfiles, `Version`, the kept answers, Code tasks, and the reader of ranges of D17, which says whether an update fits what the project asks for or its file changes too. New are the order, the daily look and the rows of the page.

**What it overlaps with.** D14 and 6.1: the same rows, each with one next step. 5.4: the same button, so it is done here and leaves package 5. Package 5's updates of the list are D18.

**Size:** two pull requests. F1, seeing them: about 190 lines of Rust and 110 in the window. F2, the tasks and the daily look: about 120 and 70. The daily look is part of F2.

**Three ideas from DevGuard,** weighed, and all three left for after version 1. Only the ideas and the behaviour of DevGuard and Renovate were looked at; both are AGPL-3.0, and no code or text of theirs is used.

| Idea | What it gives | Cost, about | Recommendation |
|---|---|---|---|
| "This does not affect me", with a reason, kept and shown | The page can say "All good" again, and keeps why. Never for a harmful version; for one project, one report and one version, so a new report asks again | 70 Rust, 60 window | First after version 1. A warning that cannot be closed teaches people to pass over all of them |
| A project's packages as a CycloneDX file | A standard list for a customer or another scanner. Most people here will not need it | 120 Rust, 15 window | After version 1, when somebody asks for it |
| How likely an attack is (EPSS) | An order among vulnerabilities that nobody has seen used yet | 40 in the script, 20 Rust, a new layout of the list; its size was not measured | No for now. The lists of ENISA and CISA say what has happened, and a probability is hard to explain in plain words |

Outside version 1: scanning containers, infrastructure files, licences or the person's own code, and compliance reports.

## Approval and sandbox

The store runs in the app and executes nothing. Code from packages runs only in the isolation of the command that installed it, or where the person runs the project. The grant to fetch packages is one for the app, given on a card, listed in Settings and revoked there. A refusal by rule 1 or 2 cannot be granted. The assistant has no tool to change the rules, the exceptions or the list.

## Rows suggested for the plan

For `docs/plano-de-implementacao.md`, section "Versão pessoal 1", between V1.3L and V1.4. The totals are not edited here.

| ID · nome | Entrega | Dep. | Tam. | Verificação | Est. |
|---|---|---|---|---|---|
| V1.7 `builtin-three` | Three.js incluído para as aplicações do chat | — | S | Um jogo 3D pedido no chat abre sem rede | `[ ]` |
| V1.8 `package-watch` | Pacotes de cada projeto, comparados com a lista incluída, e a página simples | — | M | Um lockfile com uma versão denunciada mostra o aviso, sem rede | `[ ]` |
| V1.9 `package-store` | O armazém e as caches por projeto, desligado por defeito | V1.8 | L | npm, pip, uv e cargo instalam numa caixa sem rede; com o Privado, só o guardado | `[ ]` |
| V1.10 `package-rules` | Espera de 7 dias, lockfiles, nomes, limites e cartões; o armazém liga-se | V1.9 | M | A tabela de regras da proposta, caso a caso | `[ ]` |
| V1.11 `package-alerts` | Atualizar a lista e tratar denúncias tardias | V1.10 | M | Uma denúncia nova retira o pacote e avisa no Hoje | `[ ]` |
| V1.12 `package-page` | Vista avançada, espaço, limpeza e percurso completo | V1.11 | M | Uma pessoa sem conhecimentos técnicos diz o que precisa dela | `[ ]` |

V1.4 then depends on V1.12, so that the walk covers the page. V1.7 can go into the owner's test build (V1.5). After v1: `package-clones`, `package-private-registries`, `package-more-languages`, `package-signatures`, and the Flatpak store with V1.3F.

## Risks / Trade-offs

- **An attack that nobody reported passes.** → Seven days, the isolation, and the page's own words about it.
- **We maintain part of three registries' formats.** → Recorded answers in tests, a weekly live check outside CI, and an upstream that can be replaced (D1).
- **Ending TLS inside the app looks alarming.** → Five hosts, a key that never leaves memory, a certificate seen only in the isolation, and a test that no system or user trust store changes.
- **The store reads hostile input** from commands and registries. → Strict grammars, size limits, fuzz tests for the parsers, and a security review before it is turned on.
- **An older version may have a known vulnerability that the waiting one corrects.** → Shown, with one action to use it now.
- **A false report blocks a good package.** → Withdrawn reports clear at the next update. There is no way to force it before that.
- **Other tools** (pnpm, Yarn, Poetry) were not tried. → Package 3 tries them and lists what works.
- **v1 gets later.** → V1.7 and V1.8 are useful alone if the rest has to wait.

## Open Questions

For the owner, each with the default used if he does not answer:

1. **Do all six packages come before v1?** Default: yes. The smallest useful set is V1.7 and V1.8.
2. **How many days does a new version wait?** Default: 7.
3. **Is one yes enough for Cortex to fetch packages in every project?** Default: yes, once, and it can be taken back.
4. **Are npm's install scripts off?** Default: yes; the assistant can run named ones in the isolation.
5. **What is it called on the screen?** Default: "Pacotes de código".
6. **How much space may it use?** Default: 5 GB.
