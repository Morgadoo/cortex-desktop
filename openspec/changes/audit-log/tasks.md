# Tasks: audit-log

## 1. The log: entries, chain, rotation (storage layer)

- [x] 1.1 `chat/storage/audit/`: `Entry`, `Kind`, `Outcome`, `Decider`, `ModelUse`, `ArtifactRef`; `record()` masks every text field (D1, D4)
- [x] 1.2 `chain.rs`: raw-line hashing, segments of 2,000, head and anchor, verification with the first problem, retention (default 90 days, policy file), clearing with a `cleared` entry (D2, D3)
- [x] 1.3 `export.rs`: CSV as before, JSON Lines with the head first
- [x] 1.4 Tests: edits, deletions, a removed tail and a missing segment are found; rotation and retention stay verifiable; clearing leaves one verifiable `cleared` entry; export lines verify against the head

## 2. Always encrypted

- [x] 2.1 `at_rest`: `chat/audit` in `ALWAYS_SEALED`; the keyless lock covers every always-sealed folder (D10)
- [x] 2.2 Test: with the switch off and the key held, the log's files are sealed

## 3. Writers

- [x] 3.1 Tool calls: `guarded_call` takes the turn's gate and keeps ids and hashes after a confidential read; the other writers move to the new `Entry` (D4)
- [x] 3.2 Approvals: `timed_out`, decider, agent (`Why::agent`, `Host::act_as`), masked arguments, in `base/approval.rs` and the connectors' gate (D6)
- [x] 3.3 Route per turn and egress per cloud request at the listed sites; `Gate::pass_artifact` records ids (D5)
- [x] 3.4 Agent runs (`started`, `done`/`failed`, trigger, `report` hook) and ACP `external_tool` entries (D8)
- [x] 3.5 Tests through real code paths: a known secret and a confidential artifact never reach the log's files; a timeout is `timed_out`; cloud egress names the provider and the artifact ids; a local turn has no egress

## 4. "Always allow" grants

- [x] 4.1 `chat/storage/grants.rs` replaces `ChatState::allowed`; every "Always allow" path grants and records; the main tool path honours a grant only without an always-ask reason (D7)
- [x] 4.2 Tests: a grant survives a new `ChatState`, can be listed and revoked, and the next call asks again

## 5. Commands and settings

- [x] 5.1 `chat_audit_summary` (verification, retention, locked), `chat_audit_view` (filters, paging), `chat_grants` (list, revoke), `chat_export_audit` (JSON Lines); generated commands and types
- [x] 5.2 Settings schema: `activity-log`, `allowed-in-chats` and `activity-log-retention` in Privacy (advanced); "Your data" (basic) opens the log

## 6. Interface

- [x] 6.1 `settings/activity-log.ts`: the card, the "Registo de atividade" dialog with filters and the chain's state, export, retention, the grants card; CSS on tokens
- [x] 6.2 Strings: `node scripts/ui-strings.mjs`; pt ("tu"), es, fr, de, ar; `npm run check:i18n`

## 7. Security and privacy review

- [x] 7.1 Review the diff (secrets, confidential content, chain bypasses, locking, HTML sinks, IPC permissions); fix findings; write them in design.md

## 8. Checks

- [ ] 8.1 App check on a private Xvfb with a fresh HOME and claude-haiku-5-5: a chat with a tool call and an approval, view the records, verify, export, revoke a grant; screenshots; remove test data
- [ ] 8.2 CONTRIBUTING "Before you push", `LC_ALL=C scripts/generate-types.sh --check`, `openspec validate audit-log --strict`
