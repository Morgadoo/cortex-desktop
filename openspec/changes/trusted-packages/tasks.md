Each group is one package: one branch and one pull request, in this order. The app works after each merge. S, M and L are the plan's sizes. New strings go into the five languages in the package that adds them.

The owner asked for the store before version 1. The open questions of the design have a default each, which holds until he decides otherwise.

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
- [ ] 3.3 Rows in `docs/network.md`, and fetching with fixed hosts and headers; tests for redirects, sizes and other methods. It also keeps the registries' answers in `meta/`, for use without a network (D5). The conditions are in D16
- [x] 3.4 The certificate in memory; test that no trust store of the system or the person changes
- [x] 3.5 The static helper, and a socket for each command, in bubblewrap and in Podman with SELinux enforcing
- [x] 3.6 A project's own caches; stop mounting the shared folder and volume, then remove them
- [x] 3.7 Refuse malicious versions and wrong checksums, with a sentence for the assistant
- [ ] 3.8 Privado, no internet, and a chat that read confidential content: stored packages only. Done: with Privado on, or for a chat that holds or refers to confidential content, no registry is asked (`Purpose::Packages`). Missing: serving what is stored then, which needs the answers kept in `meta/` (3.3)
- [ ] 3.9 The activity log's new kind
- [ ] 3.10 Live check, run by hand: npm, pip, uv and cargo, then pnpm, Yarn and Poetry, in both backends; write what works in `docs/live-checks.md`
- [ ] 3.11 Run the checks listed in CONTRIBUTING.md under "Before you push"

## 4. V1.10 `package-rules` (M): rules and questions

- [x] 4.1 The rules of design D7 as one function without I/O; a test for each rule and for their order
- [x] 4.2 Read the committed lockfile of the main checkout; test that an edit in the task's copy gives no exception
- [x] 4.3 Ask about new packages, by how old the package is. Names like those of widely used packages were measured and left out: the list and this question already cover nearly all of them (design D7, with the numbers)
- [x] 4.3a Mark in the list what is already used in attacks (ENISA's file, with CISA's list), and put it first on the page with its source
- [ ] 4.4 Limits on new and missing names; replay the lockfiles of ten public projects and adjust the numbers. Limits of work and disk over all commands (D16)
- [ ] 4.5 The first-use card and the cards for doubtful cases; grants listed and revoked in Settings; runs with nobody to answer
- [ ] 4.6 npm scripts off, and the list of those not run
- [ ] 4.7 Security review of packages 3 and 4
- [ ] 4.8 Turn the store on for isolated commands on Linux; a user journey that installs a package from a registry on this computer
- [ ] 4.9 Run the checks listed in CONTRIBUTING.md under "Before you push"

## 5. V1.11 `package-alerts` (M): reports that come later

- [ ] 5.1 `Purpose::PackageReports`; update by changed records, with the full download after a long gap
- [ ] 5.2 Compare stored files and inventories again; stop serving what was reported
- [ ] 5.3 The alert in Hoje and on the page; what is known and what is not; clear it when the report is withdrawn
- [ ] 5.4 "Replace it" opens a Code task with the package, the versions and the report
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
