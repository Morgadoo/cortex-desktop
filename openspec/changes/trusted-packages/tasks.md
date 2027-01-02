Each group is one package: one branch and one pull request, in this order. The app works after each merge. S, M and L are the plan's sizes. New strings go into the five languages in the package that adds them.

The owner asked for the store before version 1. The open questions of the design have a default each, which holds until he decides otherwise.

## Order until version 1

Packages 3 and 4, with 6.3, and the updates of the list, in nine pull requests. Each needs the ones before it, and the store stays off in release builds until E. The sizes are estimates, in lines without tests.

| | What | Tasks | Needs | Rust | Window |
|---|---|---|---|---|---|
| A | Fetching, and stored packages only | 3.3, 3.8 | 3.1–3.7 | 800 at most | none |
| B1 | The rules applied in the store, and the questions as values | 4.3b | A: the times and the project with each request | 450 at most | none |
| B2 | Limits on names, work and disk, and work that stops when its connection closes | 4.4 | B1: what a package brings, and the questions | 420 at most | none |
| C1a | Which version ranges a project and its packages ask for | 4.5a | B1 and B2 | 280 | none |
| C1b | Which version that waits is needed, and saying so | 4.5b | C1a | 300 | none |
| C2a, 1 | What a person allowed is kept, the switch, and what a card lists; nothing shows a card | 4.5c | C1b: what a card has to list | 450 | none |
| C2a, 2 | The card, from the command to the chat, and runs with nobody to answer | 4.5d | 4.5c | 300 | 160 |
| C2a, 3 | Names that do not exist, many new names, the first use, and `uv pip` | 4.5e | 4.5d | 300 | none |
| C2b | Settings: the switch and what was allowed | 4.5 | 4.5e | 130 | 130 |
| D | The limit of space, npm's scripts off, and the activity log | 6.3, 4.6, 3.9 | C: asking before something in use is removed | 230 | 60 |
| U | The list of reports updated every day, signed with a key of its own | 5.1, 5.2, 5.3 | D; the public key, which the owner makes | 220, and 90 for the workflow; 380 at most in all | 50 |
| E | The security review, turning the store on, and a journey | 3.10, 4.7, 4.8 | A to D and U merged, the owner's reading, and a person's yes | 40 | none |

F, updates, comes after E. It is agreed in outline (design D19), in two pull requests of about 300 and 190 lines, and no code of it is written before E is done.

Later: the rest of packages 5 and 6.

## 1. V1.7 `builtin-three` (S): 3D apps and games work offline

Merged with PR #347 on 31 December 2026, before the rest of this proposal. In the repeated requests for 3D games no run stopped to ask for the library.

- [x] 1.1 Add Three.js, pinned in `package.json`, to the bundles of `scripts/build-webview.mjs` and to `LIBRARIES` and `APP_LIBRARIES`; record its size and its licence notice
- [x] 1.2 Replace the CDN addresses of the same version, also in an import map; Three.js numbers its versions `0.x`, so compare the minor number
- [x] 1.3 Tell the model that it is there, and how to load it
- [x] 1.4 Test that an app with a 3D scene draws with no network; repeat the two requests that stopped on 30 December
- [x] 1.5 Run the checks listed in CONTRIBUTING.md under "Before you push"

## 2. V1.8 `package-watch` (M): know what each project uses

- [x] 2.1 Crate `cortex-packages`: names and versions of the three ecosystems, with their ordering rules
- [x] 2.2 Read `package-lock.json`, `pnpm-lock.yaml`, `yarn.lock`, `uv.lock`, `poetry.lock`, `requirements.txt` and `Cargo.lock`; an unknown layout gives "not known"; tests with real and damaged files
- [x] 2.3 A script that makes the compact list from OSV's files, with sources and licences in `THIRD-PARTY-NOTICES.md`; one job of the release makes the list for all its packages, and the size is recorded (design D10)
- [x] 2.4 Match versions with reports: exact versions, ranges, whole packages and withdrawn reports; compare a sample with OSV's own answers
- [x] 2.5 Format `packages` in `cortex_store::data_folder` and `docs/data-formats.md`
- [x] 2.6 The simple page with the states of design D14, its entry in Código and a line in the project page
- [x] 2.7 Test that opening the page makes no connection
- [x] 2.8 Run the checks listed in CONTRIBUTING.md under "Before you push"

## 3. V1.9 `package-store` (L): isolated commands get packages

Off in release builds until package 4 is merged.

- [x] 3.1 Files by checksum: write, check, serve, and replace a damaged one
- [x] 3.2 Metadata filters for the three registries, on recorded answers; fuzz tests for the parsers
- [x] 3.3 Rows in `docs/network.md`, and fetching with fixed hosts and headers; tests for redirects, sizes and other methods. It also keeps the registries' answers in `meta/`, for use without a network (D5). The conditions are in D16
- [x] 3.4 The certificate in memory; test that no trust store of the system or the person changes
- [x] 3.5 The static helper, and a socket for each command, in bubblewrap and in Podman with SELinux enforcing
- [x] 3.6 A project's own caches; stop mounting the shared folder and volume, then remove them
- [x] 3.7 Refuse malicious versions and wrong checksums, with a sentence for the assistant
- [x] 3.8 Privado, no internet, and a chat that read confidential content: stored packages only, from the answers kept in `meta/`; the command's result says how old they are
- [ ] 3.9 The activity log's new kind
- [ ] 3.10 Live check, run by hand: npm, pip, uv and cargo, then pnpm, Yarn and Poetry, in both backends; write what works in `docs/live-checks.md`
- [ ] 3.11 Run the checks listed in CONTRIBUTING.md under "Before you push"

## 4. V1.10 `package-rules` (M): rules and questions

- [x] 4.1 The rules of design D7 as one function without I/O; a test for each rule and for their order
- [x] 4.2 Read the committed lockfile of the main checkout; test that an edit in the task's copy gives no exception
- [x] 4.3 Ask about new packages, by how old the package is. Names like those of widely used packages were measured and left out: the list and this question already cover nearly all of them (design D7, with the numbers)
- [x] 4.3a Mark in the list what is already used in attacks (ENISA's file, with CISA's list), and put it first on the page with its source
- [x] 4.3b Apply the rules in the store: `rules::decide` for each version that a tool is shown and each file that it gets, with the project of the request, its committed lockfile and the times that the registry says. Reading that lockfile makes Git fetch nothing. Until then the store refuses only what is reported or does not match its checksum
- [x] 4.4 Limits on new and missing names; replay the lockfiles of ten public projects and adjust the numbers. Limits of work and disk over all commands (D16)
- [ ] 4.5a Read the version ranges of the project's own files and of the packages shown, with limits, as npm, pip, uv, Poetry and Cargo read them (design D17)
- [ ] 4.5b Find out which version that waits is needed, and say it in the command's result, with limits on time and memory (design D17)
- [ ] 4.5c Keep what a person allowed in one project, with every checksum; the switch; what the card of a failed command lists, and what a yes to it keeps (design D17)
- [ ] 4.5d The card in the chat after the command, and runs with nobody to answer (design D17)
- [ ] 4.5e The cards for the first use, for many new names and for names that do not exist (design D17)
- [ ] 4.5 The first-use card and the cards for doubtful cases; grants listed and revoked in Settings; runs with nobody to answer. One card for each command, which lists what is needed, and a card after 20 names a day that do not exist (design D17)
- [ ] 4.6 npm scripts off, and the list of those not run
- [ ] 4.7 Security review of packages 3 and 4. Before it, the encryption setting says that the cache of packages stays plain (design D5)
- [ ] 4.8 [owner] Turn the store on for isolated commands on Linux. Only after the owner has read the review of 4.7 and what the store does, and a person has said yes to turning it on: no earlier yes counts for this, and no agent decides it. Then a user journey that installs a package from a registry on this computer
  - Before it, the helper returns to the Linux packages: `scripts/build-package-relay.sh` and `--config src-tauri/tauri.relay.conf.json` in `release.yml`, `flatpak.yml` and `smoke.yml`, and its command in `docs/releasing.md`. The test in `scripts/third-party-licences.test.mjs` that keeps it out changes with it
  - Its licence entry returns to `scripts/licences/list.json`. The helper is linked statically with the GNU C Library (LGPL-2.1-or-later), so first someone settles what that licence asks of a static program. The other way is to build it with musl, whose licence is MIT: that looks workable, as the helper uses only Rust's standard library and its crate builds no C code, but it needs the target `x86_64-unknown-linux-musl` and was not tried
- [ ] 4.9 Run the checks listed in CONTRIBUTING.md under "Before you push"

## 5. V1.11 `package-alerts` (M): reports that come later

- [ ] 5.1 `Purpose::PackageReports`; a workflow that makes, signs and publishes the list once a day, and the app that checks it and replaces its own (design D18)
- [ ] 5.2 Compare the repositories again after an update; stop serving what was reported
- [ ] 5.3 The alert in Hoje and on the page; what is known and what is not; clear it when the report is withdrawn
- [ ] 5.4 "Replace it" opens a Code task with the package, the versions and the report. The same button as 7.2
- [ ] 5.5 Test the whole path with a made-up report, also with Privado on and after a restart
- [ ] 5.6 Run the checks listed in CONTRIBUTING.md under "Before you push"

## 6. V1.12 `package-page` (M): the whole page

- [ ] 6.1 A project's packages, and one package with its versions, where it is used and the next step
- [ ] 6.2 Advanced view: reports, checksums, dates, tree, refusals, exceptions and days to wait
- [ ] 6.3 Space: the limit, what goes first, and asking before removing what a project uses
- [ ] 6.4 The review checklist of `docs/design-system.md`: keyboard, 360 px, both themes, Arabic
- [ ] 6.5 [owner] A person who is not technical says, from the page alone, whether something needs them and what they would do
- [ ] 6.6 Update `docs/versao-pessoal-1.md`, `docs/network.md`, `changelog.md` and the plan
- [ ] 6.7 Read layout 13 of `pnpm-lock.yaml`, once pnpm 13 is out and the layout is final. Until then the page says that it does not know the file
- [ ] 6.8 Run the checks listed in CONTRIBUTING.md under "Before you push"

## 7. Part F `package-updates` (M): newer versions

- [ ] 7.1 What each project could be updated to, in the order of design D19, with what waits and until when
- [ ] 7.2 One button for one update and one for all the small ones, each a Code task in its own copy with the project's tests
- [ ] 7.3 The daily look, off until the person turns it on, with a `Purpose` of its own and its row in `docs/network.md`
- [ ] 7.4 Run the checks listed in CONTRIBUTING.md under "Before you push"
