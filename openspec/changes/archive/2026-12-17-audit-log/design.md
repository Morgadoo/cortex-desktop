## Context

The activity log (`src-tauri/src/chat/storage/audit.rs`, storage layer) is one JSONL file a month, read, appended and written back whole through `at_rest`. Four places write to it: the engine's `guarded_call` (every tool call of a turn), `base/approval.rs` (the chat's approval card), `script_tools/calling.rs` (a written tool called by another) and `turn/app_calls.rs` (mini apps and MCP views). Settings → Updates shows counts and exports CSV or JSON. The alignment audit (§7) lists its gaps; the proposal repeats them.

Related records stay where they are and are linked, not copied: the Decisor log (`chat/decisor-log.json`, R5.7) by decision id, `Turn.route`/`RouteNote` (R5.8) by its fields, traces by run id, R6.8's run report by artifact id once it merges.

## Goals / Non-Goals

**Goals:** one audit record for every AI action, tamper-evident, always encrypted, never holding a secret or confidential content, kept for a chosen time without ever stopping in silence, visible and exportable.

**Non-Goals:** a second log; a remote witness; replays of computer use; artifact lifecycle events; recording every network call the app makes (only model requests that carry the person's content).

## Decisions

### D1. One log, typed entries (storage layer)

`chat/storage/audit/` replaces `audit.rs`:

- `mod.rs`: `Entry`, `Kind` (closed: `tool`, `approval`, `route`, `egress`, `grant`, `revoke`, `agent_run`, `external_tool`, `cleared`, `retention`), `Outcome` (closed: `ok`, `error`, `approved`, `approved_always`, `denied`, `timed_out`, `sent`, `granted`, `revoked`, `started`, `done`, `failed`, `cleared`, `pruned`), `Decider` (`user`, `timeout`), `ModelUse` (model, provider, local, profile, reason, decision), `ArtifactRef` (id, sha256), and `record()`, the one way in. `record()` masks every text field (D4) before anything is hashed or written.
- `chain.rs`: segments, the head, appending, verification, retention, clearing.
- `export.rs`: CSV (as today, spreadsheet-safe) and JSON Lines.

Entries keep the old flat fields (conversation, agent, tool, arguments, outcome, detail, millis) so the existing writers change little; the new kinds add optional fields (`model`, `messages`, `bytes`, `request_hash`, `artifacts`, `run`, `report`, `decider`). Strings for `kind` and `outcome` become enums (CONTRIBUTING: closed sets are enums). No migration: the old `AAAA-MM.jsonl` files are ignored, and sealed at start like the rest of the folder.

### D2. Hash chain over raw lines

A stored line is `{"hash":"<sha256 hex>","entry":{…}}`. `entry` holds `seq` (from 0, never reused) and `prev` (the previous entry's hash; 64 zeros for the first). `hash = sha256(entry's exact JSON text)`. Verification reads `entry` as `serde_json::value::RawValue`, so it hashes the bytes as written and a later field added to `Entry` cannot break old lines.

Alternatives: hashing a re-serialised struct (fragile across schema changes); a Merkle tree (no need: the log is read in order).

### D3. Segments, head, rotation and retention

- Entries go to numbered segments `chat/audit/seg-<8 digits>.jsonl`, `SEGMENT_ENTRIES = 2,000` each; a full segment starts the next one. Nothing ever stops writing (the old 50,000-a-month cap is gone). Each write rewrites only the current segment (≤ about 1 MB), sealed.
- `chat/audit/head.json` (sealed): current segment, next `seq`, last hash, and the anchor: the first kept `seq`, the hash before it and the first kept segment. Verification starts from the anchor, so pruning old segments leaves the rest verifiable.
- Retention (`chat/audit/policy.json`): default **90 days** (report 09 §6.6, "90 dias" for agent recordings; the old log kept a year). Alternatives in an advanced setting: 30 days, 365 days, forever (the owner's rule: several valid answers, a default plus a setting). At most once a day, on a write, whole segments whose newest entry is older than the limit are removed, oldest first, the anchor moves past them, and a `retention` entry says how many entries went.
- Clearing removes every segment, moves the anchor to the current head and writes a `cleared` entry that continues the chain: the log then shows that it was cleared, when, and how many entries it held. The page-read log is cleared with it, as before.
- One writer at a time within the process (`file_lock` on the head). The terminal CLI writes from another process; a race there can lose one entry (the head check then reports the tail as unverified). Accepted: the CLI is a developer tool.

Verification walks segments in order and reports the first problem by kind: `edited` (hash mismatch), `broken_link` (a `prev` that does not match: an entry deleted or reordered), `missing_segment`, `missing_tail` (the head points past the last entry), `damaged` (unreadable line or file), `no_head`. The result says how many entries verified.

What it cannot do: anyone holding the at-rest key (the person's own account, through the keychain) can rewrite the whole log and its head consistently, or delete the folder. A local log cannot prevent that; it makes edits by anything else (another program, a synced copy, a model with file access, which the kernel's guardrail already refuses for `chat/audit`) visible. Stated in the card's help text, not promised away.

### D4. What is never written

- **Secrets.** `record()` passes `arguments` and `detail` through the vault mask with the current call's secrets (`vault::current()`, set by `guarded_call`) and through `cortex_kernel::privacy::mask_secrets` (key shapes and `password:`-style labels). Approval arguments now get both (they had neither).
- **Confidential content.** `guarded_call` gets the turn's artifact gate. When the gate has let confidential or restricted content through to a model here (`read_confidential`, which a confidential chat sets at the start of every turn), the tool entry keeps only the argument fields named as ids (`id`, `*_id`, `ids`) whose values are UUIDs (anything else under such a name is dropped, since a model chooses it) and `sha256:<hash> (<n> characters)` of the arguments and of the result. A model on this computer may quote such an artifact in a tool's arguments or read it in a result; neither reaches the disk.
- **Egress.** Message count, bytes, a hash of the request and artifact ids; never text.

### D5. Route and egress

- **Route** (`kind: route`): written once per turn in `traced_turn`, before the external-agent branch, with the requested and concrete model, local or cloud (`artifact_gate::reader_of`, the same test the gate uses), the profile and reason from `RouteNote`, and the Decisor's decision id. One per turn: every answer has its why.
- **Egress** (`kind: egress`): written before each request to a model that is not on this computer, at the request sites that carry the person's content: the turn's steps (each attempt, the fallback model included), `connect::ask_text_gated` (titles, follow-ups, translations and other errands), compaction, chat cards, the review handler, the plan-check call in `runner.rs`, the canvas app model and the Decisor's cloud scorer. Fields: provider (the vendor), model, conversation, run, message count (`chat_history.len()`), bytes (`serde_json` size of the request, close to what goes on the wire), `request_hash`, and `artifacts`: the ids the gate let through to that reader (`Gate::pass_artifact` records ids; `pass` stays for callers without one).
- Not yet recorded: voice (speech-to-text, text-to-speech), image and video generation, embeddings, and the local API server's forwarding (its caller sent the content). Named here so the card does not promise more.

### D6. Approvals: who, when, how

`base/approval.rs` and `tools/approvals.rs` (the connectors' gate) both record an `approval` entry:

- `decider: user` with `approved`, `approved_always` or `denied`; or `decider: timeout` with `timed_out` when the card's wait (15 minutes) ran out. A timeout still denies the call; it is only no longer recorded as the person's refusal.
- The agent: `Why` gains `agent`. `TauriHost` learns the turn's agent once it is known (`Host::act_as`, a no-op elsewhere) and fills it in; ACP permission requests pass the external agent's name. The connectors' gate looks up the conversation's agent.
- Arguments masked as in D4.

### D7. "Always allow" grants

`chat/storage/grants.rs` keeps grants in `chat/grants.json` (sealed when encryption is on): id, conversation, tool, agent, when. It replaces `ChatState::allowed`, which lived in memory. A grant is made by "Always allow" on the chat's card (agent ask-first policy, organisation and other changes, and the main tool path) and holds in that chat until revoked; the main path honours it only when the call has no destructive or always-ask reason and the Decisor raised no risk, so a grant never silences the cards that every mode shows. Granting and revoking write `grant` and `revoke` entries. Settings → Privacy → "Allowed in chats" lists them with the chat's title and revokes each; grants of deleted chats are dropped when listed. The connectors' own "Always allow" (tool policy, Ligações) and Settings' untrusted-content exceptions keep their places and lists; the card links to Ligações.

### D8. Agent runs and external agents

- `scheduled::run_task` writes `agent_run` `started` and `done`/`failed`, with the task, the agent, the conversation and R6.8's trigger (schedule, manual, folder, feed, api). The end entry's `report` is the run id that R6.8's run report and kept files carry (`run_results::record` now returns it), so the log and the artifact store point at each other.
- Agent machines (R6.4): every `computer` call inside an agent's machine, `start_machine` included, writes a `machine` entry with the action, its masked input, the agent and how it ended (a screenshot's image is never kept). The approval rules for calls inside the machine (`Effects::InsideMachine`) are R6.4's; a chat grant never covers a call they make ask in every mode.
- ACP: `acp::Event::Tool` carries the tool call's title and its `rawInput`; `external_turn` records an `external_tool` entry with the agent's name. CLI agents (no ACP) report no tool calls; their runs are covered by the route entry.

### D9. Interface

- The `activity-log` card moves from Updates to Privacy (advanced). Seeing what the AI did is for everyone, but the basic level is fixed at fifteen settings (a product invariant with its own test), so "Your data", which is basic, gets an "Activity log" button that opens the same dialog. It shows counts, whether the chain verifies (in one sentence), the retention, "View" (the "Registo de atividade" dialog), export and clear.
- The dialog lists the newest entries first (500 at a time, "Show more"), with filters: chat or agent, tool (text), cloud only, approvals only. Each row: time, kind icon, what, outcome, chat/agent; egress rows show provider, model and size. Model output never reaches the page as HTML (text nodes only).
- Export: JSON Lines (`cortex-activity-<date>.jsonl`): the first line is `{"chain": {head, anchor, entries, verified}}`, then each stored line as written, so anyone can check the hashes. CSV stays.
- `activity-log-retention` (advanced): 30 / 90 / 365 days / forever.
- `allowed-in-chats` (advanced): the grants list.
- CSS on tokens only; strings in five languages, "tu" in pt.

### D10. Encryption, always

`cortex_store::at_rest::ALWAYS_SEALED` gains `chat/audit`. With the general switch off the app already holds the key at start (B5) and seals those folders; without a key it now locks every always-sealed folder (it locked only the artifact store), so nothing is written in the clear: a write fails, is logged, and the card says the log is locked. Turning the switch off keeps `chat/audit` sealed.

## Layers, approval and sandboxing

All new modules are in the storage layer (`chat/storage/audit/`, `chat/storage/grants.rs`); the engine (turn layer) and commands call down into them. Nothing here runs commands, reads files for a model or lets a model act: the change only records. The model cannot reach the log through tools: the kernel's guardrail already refuses writes under `chat/audit`, and the log is sealed.

## Security and privacy review

Reviewed the whole diff for secrets and confidential content on disk, ways around the chain, locking, HTML sinks, IPC and permission changes. Found and fixed:

1. **Model-chosen text under an id's name.** `withheld` kept any value under `id`, `*_id` or `ids` up to 200 characters, so a local model that had read a confidential note could put its text in `note_id` and it would be stored. It now keeps only values shaped like the app's ids (UUIDs, at most 20 in a list); the test puts the secret under `note_id` and checks it is gone.
2. **A lost head hid a removed tail.** Deleting the newest entries together with `head.json` looked like a missing head, and the next write rebuilt it from what was left and carried on, so the gap no longer showed. The rebuild now writes a `rebuilt` entry, so it stays visible in the log and in the export.
3. **"Always allow" on the main path denied in Ask mode.** A granted call skipped the card but then fell through to `mode_approves`, which refuses changes in Ask mode. A grant now approves (still never for destructive, always-ask or Decisor-raised calls).
4. **Approval arguments were stored unmasked** (before this change). Both approval paths now pass the vault and secret-shape masks.

Checked and left as they are:

- Every text field goes through `record()` (vault secrets of the current call, then key and password shapes, then a 300-character cut). The turn tests feed an `sk-…` key and a confidential notebook through real turns and search every file under `chat/audit`, raw and decrypted.
- Egress entries hold provider, model, purpose, message count, bytes, a hash of the request and artifact ids; never text. The test checks the artifact's body is absent.
- The webview builds every row with text nodes (`textContent`), no `innerHTML`. New commands (`chat_audit_view`, `chat_grants`) are in the generated permission list like the others; revoke takes a grant id and only removes it.
- Export writes plaintext JSON Lines or CSV to a file the person picks in a save dialog: that is its purpose. CSV cells are formula-safe.
- Persisted grants: the agent ask-first grant now survives a restart (it lived in memory). It never covered the always-ask reasons, which the tool path checks separately; the Settings list shows each with its chat and revokes it.
- A model cannot change the log through its tools: any change that names the app's data folder asks in every mode (`names_protected`), a grant does not cover it, and the files are sealed.

Known limits, written here so nobody relies on more:

- Whoever holds the keychain key can decrypt, rewrite and re-hash the whole log, and removing the whole `chat/audit` folder leaves nothing to compare with. The chain proves accidental damage and partial edits, not resistance to the owner's own account. An exported head kept elsewhere is the way to pin it.
- `file_lock` serialises writers in one process; the CLI (`cortex` commands run from a terminal) writes from another and is not covered. Rare in practice; a clash shows as a broken link, not silent loss.
- Egress is not yet recorded for voice, image and video generation, embeddings and the local API server; the mini app's requests carry no artifact ids; a notebook passed by title only has no id. Follow-ups in the roadmap.
- A write while the key is missing fails and is logged by the app; the card says the log is locked, and those actions are not recorded.

## Risks / Trade-offs

- Each write rewrites the current segment (≤ 2,000 entries): a turn with many tool calls writes a few MB. Acceptable; bounded by the segment size.
- Egress per model request makes a long agent turn verbose; the view's filters and the per-turn route entry keep it readable.
- Grants per chat persist across restarts: a person who forgot one can find it in the list. That is the point; the card says it holds until revoked.

## Follow-ups

- The known limits above: egress not yet recorded for voice, image and video generation, embeddings and the local API server; the CLI's writes not serialised with the app's; actions not recorded while the key is missing.
