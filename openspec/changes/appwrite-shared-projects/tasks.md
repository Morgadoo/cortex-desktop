Each group is one package: one branch and one pull request, in this order. The app works after each merge. Until package 8, the row in Ligações shows only in a development build. S, M and L are the plan's sizes. New strings go into the five languages in the package that adds them.

No package starts before the owner accepts this proposal and says when the code may start (design, Open Questions).

## 1. R10.9 `cloud-contract` (M): what Appwrite really does

- [ ] 1.1 Record the decision in `docs/reports/DECISOES.md` and the rows of design D11 in `docs/plano-de-implementacao.md`; run `python3 scripts/measure-plan.py --check`
- [ ] 1.2 Crate `cortex-cloud` with the fake server behind `test-utils`: sessions, teams, rows, permissions, Realtime and failures
- [ ] 1.3 Contract tests that run on the fake, and on a real project when `CORTEX_CLOUD_LIVE` names one
- [ ] 1.4 `docs/cloud.md`: how an administrator applies `cloud-schema.json` to a hosted or self-hosted Appwrite, and what administrators can see
- [ ] 1.5 [owner] Create a project for tests, apply the schema, and provide two mailboxes
- [ ] 1.6 Check every **[live]** point of the design; write the results in `docs/live-checks.md`; correct the fake and the design where they were wrong
- [ ] 1.7 Run the checks listed in CONTRIBUTING.md under "Before you push"

## 2. R10.10 `cloud-sign-in` (M): connect and sign in

- [ ] 2.1 `Purpose::SharedProject` in the egress gate, with rows in `docs/network.md` and `scripts/check-network-clients.txt`; test with Privado on
- [ ] 2.2 REST client: address rules, no redirects, a closed set of errors, slower attempts after 429, 402 and 5xx; tests on the fake
- [ ] 2.3 Code by email, session in `chat::secrets`, sign out here and everywhere; test that no log, error or window message holds the session
- [ ] 2.4 Format `cloud` in `cortex_store::data_folder` and `docs/data-formats.md`
- [ ] 2.5 Ligações: "Shared projects", with advanced options on; the reserved Hub entry stays as it is
- [ ] 2.6 Run the checks listed in CONTRIBUTING.md under "Before you push"

## 3. R10.11 `cloud-sealed-items` (M): items, clocks and joining, without a network

- [ ] 3.1 Payloads, sealing tied to the share and row, and the size limit; tests with changed, swapped and cut rows
- [ ] 3.2 Clocks and the conflict rules of design D9; a test for each row of its table
- [ ] 3.3 Property test: random edits on two sides end the same and lose no text
- [ ] 3.4 Invitation code: make, read and refuse damaged ones
- [ ] 3.5 Run the checks listed in CONTRIBUTING.md under "Before you push"

## 4. R10.12 `share-a-project` (L): choose, preview, invite, join

- [ ] 4.1 What may go: `classification` in a note's properties, the task rules, the files that never go, the sensitive data check; a test for each line of design D6
- [ ] 4.2 Share screen: ticks, everything that will go, who will receive it, what administrators can see
- [ ] 4.3 Create the share, invite, cancel an invitation, `cortex://join`, paste a link, join with the code; continue after a stop at any step
- [ ] 4.4 First copy on the second computer, with names checked and no file replaced
- [ ] 4.5 A new kind in the activity log, with no text of the items
- [ ] 4.6 Security review of packages 2 to 4
- [ ] 4.7 Run the checks listed in CONTRIBUTING.md under "Before you push"

## 5. R10.13 `share-sync-tasks` (M): tasks in near real time

- [ ] 5.1 Queue on disk, sending, catching up and tidying; tests with lost, repeated and reordered events, and with the app stopped between a send and its answer
- [ ] 5.2 Realtime: subscribe, `ping`, reconnect
- [ ] 5.3 Read and write tasks through `stored::update`, with the other person as author
- [ ] 5.4 State on the project page: up to date, waiting, offline, paused by Privado, service full
- [ ] 5.5 Privado: pause, and Resume with the list of what will go
- [ ] 5.6 Measure rows, bytes and seconds for an hour of ordinary editing; compare with the free plan
- [ ] 5.7 Run the checks listed in CONTRIBUTING.md under "Before you push"

## 6. R10.14 `share-sync-notes` (L): notes, conflicts and Undo

- [ ] 6.1 Watch the ticked notes, send after a pause, and write through `cortex-vault`; tests with an editor writing at the same moment
- [ ] 6.2 Two versions of a note: keep mine, keep theirs, keep both
- [ ] 6.3 The replaced text for 30 days, and Undo
- [ ] 6.4 Text from the other person counts as content from outside; `Glossário.md` and `Regras/` never come in; tests
- [ ] 6.5 A note deleted on the other side is never deleted here without asking
- [ ] 6.6 Run the checks listed in CONTRIBUTING.md under "Before you push"

## 7. R10.15 `share-leave-delete` (M): leave, stop, erase

- [ ] 7.1 Leave; stop sharing and remove the other person; continue after a stop at any step
- [ ] 7.2 List again and say "erased" only when nothing is left
- [ ] 7.3 Deleting a shared project here asks whether to leave or stop sharing first
- [ ] 7.4 Rows gone without an explanation: say so, and send again only after asking
- [ ] 7.5 Test: a removed member gets nothing new, by REST or by an open Realtime connection
- [ ] 7.6 Run the checks listed in CONTRIBUTING.md under "Before you push"

## 8. R10.16 `shared-projects-proof` (M): prove it and show it

- [ ] 8.1 Journey `shared_projects.py` in `e2e/user-journeys/`: two copies of the app and the fake server; share, edit on both sides, work offline, conflict, leave, erase
- [ ] 8.2 Second security review, against the threat model
- [ ] 8.3 [owner] The same path on the real service with two people, by `docs/live-checks.md`, for a week of ordinary use
- [ ] 8.4 Screens in light and dark, in Portuguese and Arabic; the design system's checklist
- [ ] 8.5 Show the row in Ligações in released builds, only after 8.2 and 8.3 pass; `changelog.md`
- [ ] 8.6 Run the checks listed in CONTRIBUTING.md under "Before you push"
