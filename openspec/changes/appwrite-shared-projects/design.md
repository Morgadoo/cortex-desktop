## Context

Verified in the code at `3c470e4b1`:

- `src-tauri/tauri.conf.json`: `connect-src` allows the app's own protocols and `ws://127.0.0.1:*`. The window reaches nothing outside.
- `src-tauri/src/chat/models/egress.rs`: every connection asks one gate, with a `Purpose`. With Privado on, only this computer passes.
- `src-tauri/src/chat/storage/secrets.rs` (`chat::secrets`): the local profile's store in the OS keychain.
- `src-tauri/src/chat/storage/sync.rs`: one person's devices, one passphrase, the newer edit wins. It copies a fixed list of paths, so a new `chat/cloud/` folder stays out of it.
- `src-tauri/src/chat/grounding/project_tasks/stored.rs`: a project's tasks are one `task-list` artifact, and each change is a version.
- `src-tauri/src/chat/grounding/notes.rs` and `src-tauri/crates/cortex-vault/src/files.rs`: a project's notes are Markdown files in a folder the person attached. `create_with_text` never replaces a file; a save fails when the file changed meanwhile.
- `src-tauri/src/chat/grounding/project_rules.rs`: `Glossário.md` and `Regras/` in that folder steer the project's agents.
- `src-tauri/crates/cortex-artifacts/src/envelope.rs`: `Classification::stays_here` is true for `confidential` and `restricted`. Notes have no classification today.

Appwrite's behaviour comes from its documentation, or from its public source (`main`, read on 30 December 2026) where the documentation is silent. The cloud may run something else. Points marked **[live]** are checked against the real service in package 1, before anything is built on them.

## Goals / Non-Goals

**Goals:** the slice in the proposal; nothing to run besides Appwrite; no lost work, whatever the cloud does.

**Non-Goals:** what the proposal lists as out of scope. In particular, two people typing in the same note at once: report 10 §3.4 rules it out.

## Decisions

### D1. Rust talks to Appwrite, over REST and WebSocket

| | Rust, REST and WebSocket | Web SDK in the window |
|---|---|---|
| CSP | Unchanged | `connect-src` must open to any `https:` and `wss:` host, because a self-hosted address is not known when the app is built |
| Session | Keychain, never in the window | Cookie or the window's local storage |
| Privado | The one egress gate | Outside the gate |
| Size | Nothing new: `reqwest` and `tokio-tungstenite` are already dependencies | `dist/iife/sdk.js` of 30.1.0 is 660 kB as published |
| Tests | A fake server on this computer, no window | A browser, or mocks of the SDK |
| Cost | We write about 15 calls and the Realtime messages | Those are ready |

Rust wins on everything except the last row. The official Rust SDK is a server SDK, meant for API keys, and Appwrite does not offer Realtime to server SDKs. The Realtime messages (`authentication`, `subscribe`, `ping`) are not documented; they come from the source of the official Web SDK **[live]**.

### D2. The app ships with no address and no project ID

A project ID is public by design, so hiding it protects nothing. It is left out for another reason: `goal.md` allows no call to something the person did not set up, and report 10 §3.4 rules out a central service run by the Cortex project. Shipping the owner's ID would make him the host of every user's data.

The first person types the address and project ID in Ligações. The second gets both in the invitation code (D5). A self-hosted Appwrite is the same two fields, after applying `cloud-schema.json`. Only `https` is accepted, or this computer. Redirects are refused (`support::http::direct_client`). There is no API key anywhere: setting up the schema is done by the project's administrator, outside the app.

### D3. Sign in with a code by email

`POST /account/tokens/email`, then `POST /account/sessions/token` with the six digits. There is no password to keep and no page to return to. The session is the `a_session_<project>` cookie in the response, kept in `chat::secrets` as `cloud:session` and sent as that cookie **[live: requests with no `Origin` are accepted, and this sign-in marks the email as verified, which the table permissions need]**. It lasts 90 days. The window learns only the email address and whether the person is signed in.

### D4. Contents are encrypted before they leave

Appwrite has no end-to-end encryption. Without our own, anyone who administers the project, at the owner's or at Appwrite, can read every row and file. Its encrypted columns need a paid plan and are decrypted by the server.

So each share has a random 32-byte key, and every payload is sealed with XChaCha20-Poly1305 (already used by `sync.rs`) and a random nonce. The share ID, row ID and format are authenticated with it, so a row cannot be passed off as another.

What this does and does not mean:

| Administrators cannot | Administrators can |
|---|---|
| Read notes, tasks, note names or the project's name | See email addresses, sign-in times and IP addresses, who shares with whom |
| Change content without it being refused | See when each change is made and its approximate size |
| | Delete or withhold rows, or close accounts |

The key exists only on the two people's computers and in the code. If both lose it, the cloud copy is unreadable, and the files remain. The cost of this choice is that the server can never search the contents or run agents on them. A project "managed by the server", if ever wanted, is another decision.

Two people hold the same key, so encryption does not prove which of them wrote a change. Signed changes are R10.2.

### D5. An invitation needs the email and a code

Each share is one Appwrite team, with the neutral name "Cortex shared project". The first person is its owner.

1. The app creates the team, the `shares` row and the first revisions, then calls `createMembership` with the email and the role `member`.
2. Appwrite sends the email. Its link is `cortex://join?…`, a scheme the app already registers. `src-tauri/src/chat/integrations/links.rs` gains this link, which only opens a screen and never accepts by itself. Some mail programs drop such links, so the screen also takes a pasted link **[live: a `scheme` platform is accepted as redirect, and the link survives common mail programs]**.
3. The first person sends the code by another route, such as a message or in person. It holds the address, project ID, share ID and key. The app says that whoever has it, and access to the share, can read the project.
4. The second person signs in with the invited address, pastes the code, sees the project's name and what is in it, and chooses a folder for the notes.

The app never puts the code in the email. One route alone opens nothing.

### D6. What goes, and what never goes

The share screen lists each note with a tick, none ticked at first, and the tasks as one tick. It says that later changes to ticked items go by themselves, including those the assistant makes. New notes are not added: the person ticks them. New tasks go while the tasks are ticked.

Never sent:
- a note whose properties say `classification: confidential` or `restricted`, or whose properties cannot be read (new: notes gain this property);
- the task list when its artifact `stays_here`, and any task that came from a confidential or temporary chat, or a chat that can no longer be read;
- `Glossário.md`, `Regras/`, hidden files, `.obsidian`, files that are not Markdown, and links that leave the folder;
- a task's source chat, model, reminder, decision and next step, which are personal.

Before each send, `privacy::sensitive_kinds` looks for passwords, keys, cards and bank accounts. A hit holds that item back and asks. It helps; it is not a guarantee, and the screen says so.

**Privado.** While it is on, the gate stops everything. `docs/versao-pessoal-1.md` promises that turning it off sends nothing, so sharing stays paused afterwards until the person presses Resume, which lists what will go.

The assistant has no tool to connect, invite, share or resume. Nothing here runs a command. Text that arrives from the other person counts as content from outside: when a chat reads it, `record_outside` applies, as it does for a web page.

### D7. The data model

`cloud-schema.json` in this folder is complete and ready to apply. One database, `cortex` (the free plan allows one), with three tables:

| Table | Columns | Table permission | Row permissions, set by the app |
|---|---|---|---|
| `service` | `schema` integer | read: `users` | none (row security off); one row, `current` |
| `shares` | `format` integer, `state` enum (`active`, `closing`), `meta` text | create: `users/verified` | read: the team; update and delete: its owner |
| `revisions` | `share` varchar 36, `format` integer, `payload` mediumtext; index `by_share` | create: `users/verified` | read and delete: the team; update: nobody |

On 30 December 2026 the database, its three tables and three of the policies (`session-duration`, `session-alert`, `deny-realtime-guests`) were created in the owner's trial project and read back as written here. The bucket and the platform were not. No test has used them yet, so every **[live]** point is still open.

- The team ID, the `shares` row ID and the value of `share` are the same UUIDv7. It has 36 characters, Appwrite's limit for an ID.
- Nobody can update a revision, so history is added to and never rewritten.
- A user can grant only roles they have ([permissions](https://appwrite.io/docs/advanced/security/permissions)). A stranger who writes another share's ID in `share` cannot make the row visible to that team.
- `meta` and `payload` are base64 of nonce and ciphertext. `meta` holds the project's name and icon.
- The bucket `blobs` is described but disabled. Attachments are a later package. File IDs also stop at 36 characters, so a file gets a UUID, and its SHA-256 goes inside an encrypted payload.

An opened payload:

```json
{ "item": "<uuid>", "kind": "note", "clock": { "<device>": 12 }, "at": "2026-12-30T10:00:00Z",
  "name": "Plano.md", "text": "…", "deleted": false }
```

A task has `title`, `note`, `due`, `status` and `createdAt` instead of `name` and `text`. A payload stops at 200,000 characters, about 128 KiB of note, because the free plan's Realtime messages stop at 256 KB. A larger note cannot be ticked, and the screen says why.

On this computer: `chat/cloud/connection.json` and `chat/cloud/shares/<id>.json` (items, clocks, the text last agreed for each item, what waits to be sent), a new format `cloud` at version 1 in `docs/data-formats.md`. Keys are in `chat::secrets` as `cloud:share:<id>`.

### D8. Syncing

Each revision carries the whole item and a `clock`: one counter per computer. If one clock is ahead of another in every counter, it replaces it. If neither is, the changes were made apart (D9). No computer's time of day decides order.

- **Sending.** Two seconds after the last change to an item, and at most every 15 seconds while it keeps changing. The change is first written to the local queue. The row ID is chosen then, so a repeated send gives a 409 and not a second row.
- **Receiving.** One WebSocket for all shares, subscribed to `tablesdb.cortex.tables.revisions.rows` and filtered by `share`. The event carries the row. A `ping` goes every 20 seconds.
- **Catching up.** At start, after a reconnection and every 15 minutes: rows of the share created since the last one seen, less ten minutes, ignoring those already known. Realtime is only the fast route; catching up is what makes it correct. Once a day the full list of IDs is compared.
- **Tidying.** A computer deletes a row once another row of the same item is ahead of it. The live rows stay close to the number of items.
- **Writing here.** Notes go through `cortex-vault`, and a file that changed meanwhile is read again and joined first. The text replaced is kept in `chat/cloud/` for 30 days, with Undo. Tasks go through `stored::update`, as a version.
- **Names.** An incoming name must be a plain relative Markdown path that is valid on Linux, macOS and Windows. It never replaces a file already there; it gets a number. A rename stays on the computer where it was made.

### D9. Conflict rules

| Both changed, apart | Result |
|---|---|
| A note, in different lines | Joined line by line from the last agreed text |
| A note, in the same or touching lines | Both versions are kept. Each person's file stays as they left it, and the note says "There are two versions": keep mine, keep theirs, or keep both as two notes |
| The same text on both sides | One version, no message |
| A task, in different fields | Joined |
| A task's status, done and open | Done |
| Another task field, on both sides | The later `at`; on a tie, the greater device ID. The other value stays in the list's history |
| One deleted, the other edited | The edit wins, and the item comes back |

This follows report 09 §6.4 ("versões, nunca o último a gravar ganha") for texts. For a title or a date, asking would cost more than it saves.

An incoming deletion of a note never deletes a file. The note stops being shared, and the app asks whether to delete it here too. A deleted task goes, and the list's history has it.

### D10. Leaving and deleting

- **The second person leaves.** The app deletes their membership and the key. Files stay. The first person is told.
- **The first person stops sharing, or removes the other.** With two people these are the same act: `state` becomes `closing`, then the app deletes the revisions, the `shares` row and the team, in that order. The team goes last because its role is what allows deleting. If interrupted, it continues at the next start. At the end it lists the share again and says it is erased only if nothing is left.
- **Sharing again** makes a new team and a new key. No key is ever reused with another person, so nothing needs rotating.
- **Honest limits.** The other person keeps what they already received. Erasing covers what Appwrite's API shows, not the provider's internal copies.
- **The account.** Appwrite's client documentation offers no way for a user to delete their own account **[live]**. The app offers to leave every share and sign out everywhere, and says that the administrator deletes the account.

### D11. The plan

This change is documents only. When it is accepted, package 1 edits the plan and the decisions:

| Row | Change |
|---|---|
| `DECISOES.md` | New row, 30 December: Appwrite for the online part, encrypted by the app |
| C16 | Asks for a pilot before the server. This slice is the pilot's tool, with two people; the rest of R11 still waits |
| C17, C18 | Do not apply while there is no server of our own. They stay open for R11.4 and R11.5 |
| R10.1 `team-folder-sync` | Stays as the route with no cloud, no longer first |
| R10.2 `hub-identity-signing` | Stays; needed before a third person |
| R10.3 `publish-to-hub` | Reuses the preview and the filter of D6 |
| R11.1 `hub-server-mode` | Paused: Appwrite takes the place of our PostgreSQL and object storage |
| R11.2 `hub-server-auth-roles` | Becomes teams and roles in Appwrite, for more than two people |
| R11.3 `hub-rest-api` | Paused |
| R11.4 `hub-mcp-server`, R11.5 `hub-recipe-scheduler` | Need a program that reads contents, so they do not fit encrypted shares. Decide later |
| R11.6 `hub-verifiable-deletion` | Partly covered by D10 |
| R11.8 `hub-server-connection` | Partly covered by package 2 |
| R12, R14, R15 | No change. R14's remote work does not go through Appwrite: its functions are short and would see the data |
| New rows | R10.9 to R10.16, one per package in `tasks.md`. They depend on R4.9 and R8.36, not on R9 |

The cloud version of Cortex the owner asked for on 30 December (web and mobile, in sync, with sign-in) is not in these rows. Its proposal comes after v1. Two things here must not stand in its way:

- `cortex-cloud` has no network and no Tauri, so it can also be compiled for a browser.
- D1 and D2 are for the desktop. A web client is served from an address that knows its project, and needs a session in the browser. Who hosts it is for the owner to decide then.

### D12. Layers

- `src-tauri/crates/cortex-cloud/`: payloads, sealing, clocks, joining, the invitation code. No network, no Tauri, no clock of its own. With `test-utils`, the fake server.
- `src-tauri/src/chat/integrations/cloud/` (layer 3): the REST client, Realtime, the queue, and the reading and writing of notes and tasks through `grounding/`.
- `src-tauri/src/chat/commands/cloud_commands.rs` (layer 3): what the window calls.
- `webview/pages/app/pages/connections/shared-projects.ts` and `webview/pages/app/pages/project-sharing.ts`.

## The free plan

Read on 30 December 2026. [P] is <https://appwrite.io/pricing.md>, [F] is <https://appwrite.io/docs/advanced/billing/free>. Limits are for the organization, shared by its projects [F].

| Limit | Free plan | Source |
|---|---|---|
| Database reads | 500,000 a month; each row returned counts, and an empty answer counts as one | [P], [reads and writes](https://appwrite.io/docs/advanced/billing/database-reads-and-writes) |
| Database writes | 250,000 a month | [P] |
| Storage; bandwidth | 2 GB; 5 GB a month, Realtime included | [P], [Realtime limits](https://appwrite.io/changelog/entry/2026-03-19) |
| Realtime | 250 connections at once, 2 million messages a month, 256 KB a message | [P] |
| File size; buckets; databases | 50 MB; 1; 1 for each project | [P] |
| Users; teams | 75,000 active a month; 100 for each project | [P] |
| Organization members | 1. These are the project's administrators, not the people who share | [P] |
| Projects; connected apps | 2; 3 for each project | [P] |
| Operations in a transaction | 100 | [transactions](https://appwrite.io/docs/products/databases/transactions) |
| Backups; encrypted columns; own mail server | None | [P], [encryption](https://appwrite.io/docs/advanced/security/encryption) |
| Inactivity | Paused after 7 days with no development activity in the Console | [20 February](https://appwrite.io/changelog/entry/2026-02-20-1) |
| Paused for 90 days | Deleted, with everything in it | [29 June](https://appwrite.io/changelog/entry/2026-06-29) |

Not verified: a limit of members in a team; how many sign-in and invitation emails a day; whether data sent up counts as bandwidth; whether a Realtime event also counts as a read. From the source only: 120 row creations a minute for each user and address, 10 invitations an hour for each address, 10 sign-in codes in a window for each email.

**Pausing matters most.** The changelog speaks of development activity in the Console. In a [support thread](https://appwrite.io/threads/1481574986136158322), a reply says that "API calls, SDK usage, or end-user visits" do not count; we did not confirm that its author works at Appwrite. So two people sharing every day can find the project paused. A person's files are never at risk, but a free project suits a trial, not daily use.

**Does the slice fit?** Someone who types in one shared note for four hours a day, every day, sends at most 960 revisions a day. With tidying that is 1,920 writes a day, or 57,600 a month; two people make 115,200, under half the limit. If each note is 20 kB, those revisions are about 1.5 GB a month up. Realtime brings each one back to both people, about 3 GB more. Bandwidth runs out first: one pair this busy can use nearly all of the 5 GB. The interval of 15 seconds grows with the size of the note to keep below that, and package 5 measures it.

## Threat model

| Case | What they get | What stops it, and what does not |
|---|---|---|
| A removed member | What was already on their computer | The team role goes, the rows are erased, and a new share has a new key. An open connection must also stop receiving **[live]**. Copies cannot be taken back |
| A stolen session | Encrypted rows, email addresses, and the power to delete rows. An owner's session can also invite or close the share | No contents without the key. "Sign out everywhere", Appwrite's email about a new sign-in (it skips some), 90 days at most. Every computer still has its files |
| A thief with access to the keychain | Session and key, so everything shared | Same exposure as the provider keys today. Locking the computer is the defence |
| A malicious member: bad content | Text meant to instruct agents | Content from outside (D6). `Glossário.md` and `Regras/` never come in. Names are checked (D8) |
| A malicious member: destruction | Can delete rows, or send empty notes | Files are not deleted by the other side, replaced text is kept 30 days, and a computer that sees its rows gone sends them again only after asking |
| Invitation to the wrong email | A membership: encrypted rows, their times, and the power to delete them | No key, so no contents. The app shows the address before sending and offers Cancel invitation while it waits and after it is accepted |
| The code sent to the wrong person | The key, and no access to rows | They also need the invited mailbox. Stop sharing and share again |
| Quota used up | Sharing stops: requests are refused and Realtime is off [F] | Changes wait here, nothing is lost, attempts slow down to one an hour. The app says the service is full, not that the person is offline |
| Strangers signing up to use up the quota | Accounts and rows only they can see | The project ID is not published. The administrator can set a user limit when everyone is in |
| A dishonest administrator | The right-hand column of D4 | Cannot read or forge. Can withhold changes, which looks like the other person being quiet |
| A dishonest server address in a code | The email address typed, and the IP address | The app shows the address and asks before the first request |

Session, key, code and note text never go to logs, errors or the window's storage. The activity log gains one kind: what was shared, with which share, when and how many items, never the text.

## Testing

**Without a network.** The fake server listens on `127.0.0.1` and keeps rows, teams, sessions and permissions in memory, with the same rules as D7: roles a user may grant, no updates, 36-character IDs. It can be told to answer 401, 402, 409, 429 and 5xx, to drop a request after doing it, to repeat, reorder or lose Realtime events, and to be paused. The time is given by the test. Two engines with two temporary profiles share a project through it.

A property test makes random edits on two sides, with random losses, and checks that both end the same and that no text is lost. The user journey runs two copies of the app against the fake.

**A live check.** The contract tests of package 1 run on the fake, and on a real project when `CORTEX_CLOUD_LIVE` gives an address and ID. They need two mailboxes for the codes, so a person runs them, by the steps in `docs/live-checks.md`. They do not run in CI, which has no accounts. They use a project made for tests, never one with real data.

## Risks / Trade-offs

- **The fake may be wrong.** It is built from what we read. → The same tests run on the real service in package 1 and again in the last one.
- **Undocumented Realtime messages may change.** → Catching up alone still syncs, only slower.
- **A free project pauses.** → The app says so, and work waits. For daily use, a paid plan or a self-hosted Appwrite.
- **A project belongs to one provider.** → Two fields choose another Appwrite. Files are ordinary Markdown on each computer.
- **Personal data.** Whoever administers the project becomes responsible for the email addresses in it, under the GDPR (report 10 §5.2).

## Open Questions

For the owner, each with the default used if he does not answer:

1. **When does the code start?** Default: after v1 is published. Package 1 can go earlier, since it changes nothing a person sees.
2. **A trial or for daily use?** Default: the free plan for the trial, and no paid plan without his decision. Pro is from $25 a month [P].
3. **Encrypted always?** Default: yes. The cost is no search or agents in the cloud.
4. **Is "Novo3D" only for him and people he invites?** Default: yes, and its ID is not in the app.
5. **May the project's data be used for training?** The project has a policy `ai-data` with `retention` and `training` both on. We found no documentation of it. Default: turn both off.
