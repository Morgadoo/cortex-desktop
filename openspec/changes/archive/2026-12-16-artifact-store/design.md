# Design: artifact-store

## Context

See proposal.md for why. What exists, `master` at `668f288`:

- `cortex-artifacts` (leaf crate): `Envelope` (`artifact.json`), `Envelope::new`,
  `add_version` (returns `Saved::Unchanged` when the tree hash equals the head's), `restore`,
  `Tree::from_files` / `from_entries`, `Tree::hash`, `canonical_json`, `BlobKey::of`
  (`blobs/sha256/<2 hex>/<64 hex>`), `folder_path(StoreKind, title, id, created)`
  (`<year>/<id>` sealed, `<year>/<slug>-<last 8 hex>` plain), validation on
  `Envelope::from_json`. No disk I/O.
- `cortex-store::at_rest`: one process-wide key; `write`/`read` seal and open any file under
  the settings folder while encryption at rest is on, except `chat/sandbox`, `chat/agent-runs`,
  `chat/encryption.json` and `skills`. Opt-in (Settings → Profile). `file_lock::hold` gives one
  writer per path.
- Canvases: `toolkit/canvas.rs` keeps `Canvas { id, conversationId, title, kind, versions:
  [{content, author, at}] }` in `chat/canvases/<uuid v4>.json`, at most 50 versions. Callers:
  the `canvas` tool handler (`turn/engine/handlers/team.rs`: `write_kind`, `edit`, `bundle`),
  the prompt (`turn/engine.rs` → `list_for`, `prompt`), commands (`chat_get_canvas`,
  `chat_save_canvas`, `chat_list_canvases`, `chat_list_apps`, `chat_open_app_window`,
  exports), the app scheme (`serve`), `outputs.rs`. The window reads `versions[].content`,
  `.author`, `.at` (history, comparison, restore = save of an old content).
- `cortex-traces` registry: table `artifacts (kind, id, status, version, hash, provenance,
  critical, loaded, used, created_at, last_used)`; only skills and script tools today; the
  lifecycle acts only on those two kinds and the Learning page shows only them.

## Goals / Non-Goals

**Goals:** one store that every later artifact writer uses; canvases on it with no visible
change except that history is no longer capped; sealed whenever encryption at rest is on;
deduplicated, append-only versions; nothing lost on a crash mid-save.

**Non-Goals:** see the proposal's "Out of scope".

## Decisions

### D1. Module and layers

`ArtifactStore` lives in `src-tauri/crates/cortex-store/src/artifacts.rs` (with
`artifacts/blobs.rs` for blob reading and writing), in the window-free core below the app
crate, as report 09 §6.7 and the envelope design D9 planned. `cortex-store` gains a
dependency on `cortex-artifacts` (types, hashing, layout) and on `flate2` (already in the
lock file through the app crate). The app re-exports it as `crate::chat::artifacts` from
`chat/storage/` (layer 0); `toolkit/canvas.rs` and `toolkit/outputs.rs` (layer 1) use it, so
no layer rule changes. No new process-wide static: locking reuses `file_lock`, sealing reuses
`at_rest`.

```rust
pub struct ArtifactStore { root: PathBuf, kind: StoreKind }
impl ArtifactStore {
    pub fn open(root: PathBuf, kind: StoreKind) -> Self;
    pub fn local(config_dir: &Path) -> Self;            // <config>/chat/artifact-store, Sealed
    pub fn create(&self, new: Create) -> Result<Envelope, StoreError>;
    pub fn save(&self, id: &Uuid7, save: Save) -> Result<(Envelope, Saved), StoreError>;
    pub fn load(&self, id: &Uuid7) -> Result<Envelope, StoreError>;
    pub fn list(&self) -> Vec<Envelope>;                 // invalid manifests skipped, logged
    pub fn tree(&self, version: &Version) -> Result<Tree, StoreError>;
    pub fn files(&self, version: &Version) -> Result<Vec<(ContentPath, Vec<u8>)>, StoreError>;
}
```

`Create` carries the type, title, `Source`, files, author, `AiGenerated` and `Origin`; `Save`
carries the files, `Source`, author, an optional message and an optional new title. A title
change alone updates the manifest without adding a version.

### D2. Layout

```text
<config>/chat/artifact-store/
  artifacts/<year>/<id>/            sealed layout: the id, never the title (envelope D7)
    artifact.json
    source/document.md              the head's files, as plain files of the type's format
  blobs/sha256/<2 hex>/<64 hex>     every file and every version tree, gzip-compressed
```

- `folder_path` from `cortex-artifacts` names the folder at creation; lookup by id scans the
  few year folders, so a folder made on 31 December just before midnight is still found.
- The head's files are also written under `source/`/`assets/` (and files no longer in the
  head removed), as envelope D6 asks; they are a view, never read back: reads go through
  blobs, so there is one source of truth.
- Blobs are written once (skipped when present), through a temporary file and a rename, and
  gzip-compressed (envelope D5: "stored whole and compressed"); `zcat` reads them in a plain
  store. On read each blob is decompressed and its SHA-256 checked against its name; a
  mismatch is an error, never content.
- Save order: blobs, then `source/`, then `artifact.json` through a temporary file and a
  rename, all under `file_lock::hold(<folder>/artifact.json)`. A crash leaves at worst unused
  blobs, never a manifest naming a missing blob.
- No `index/` yet: `list` reads the manifests (small JSON), which is cheaper than today's
  canvas listing, which parsed every version's text.

### D3. Encryption at rest: sealed by default (B5)

B5 is "cifrados por defeito; em claro por escolha, projeto a projeto", so the artifact store is
sealed **whatever the global switch** ("Encrypt data on this computer") says:

- `cortex_store::at_rest` holds one key, read from the OS keychain at start (`KEY_NAME`). Until
  now the key existed only with the switch on. Now the app's `unlock_at_start` also reads it
  with the switch off and, when the keychain answers that there is none, makes one and keeps it
  there (read back to be sure), exactly as turning the switch on does. A keychain that *fails*
  never leads to a new key (it could not open what the old one sealed).
- With the switch off, `at_rest` seals only the folders in `ALWAYS_SEALED`
  (`chat/artifact-store`); with it on, everything it sealed before, as before. Plain files left
  in the store (written while no key was in hand) are sealed at the next start (`hold`).
- Turning the switch on reuses the key in hand; turning it off writes the rest of the folder
  back in the clear, keeps the store sealed, and keeps the key (it is no longer deleted from
  the keychain).
- Without a key (no keychain, or it refused) the store is **locked**, as the whole folder is
  today with the switch on: nothing is written there in the clear; saving a canvas fails with
  the existing "encrypted and locked" error. This is the price of B5 on a system without a
  keychain (some bare Linux sessions); it is the same behaviour the switch already has there.
- Hook for R4.6: `ArtifactStore::open(root, StoreKind::Plain)` writes files as they are, never
  through `at_rest`; a folder the person chooses for a Projeto will be such a store. No UI now.

Option rejected: turning the global switch on by default for new installs. It would seal every
file of the data folder (not only artifacts) and is not what B5 asks; holding the key with the
switch off weakens nothing (the same key, keychain and cipher), so it was not needed.

The local store always uses the sealed layout, so a folder name never reveals a title.

**Change to envelope D7: blob names are the plain content hash**, not a keyed hash. Each device
has its own at-rest key and sync copies paths as they are, so names keyed per device would not
match across devices; a per-store salt would need the first device's salt before any other
device writes. **Cost:** someone who has the folder can test whether it holds a file they
already have (by its SHA-256) and see how many distinct files and versions there are and their
approximate sizes; they still cannot read any content, title or manifest. Revisit for the
shared team folder (R10), where the folder key is shared.

### D4. Canvases on the store

The mapping below lives in `toolkit/canvas/stored.rs`, a child of `canvas.rs` (layer 1), so
`canvas.rs` keeps its size; `canvas.rs` keeps the public functions every caller uses.

| Canvas kind | `type` | Files | `source` |
|---|---|---|---|
| `document` | `document` | `source/document.md` | `markdown`, `text/markdown`, `utf-8` |
| `sheet` | `sheet` | `source/sheet.csv` (with its `## Sheet:` sections, as today) | `csv`, `text/csv`, `utf-8` |
| `app`, one file | `app` | `source/index.html` (as the model wrote it) | `html`, `text/html`, `utf-8` |
| `app`, several files | `app` | each file at `source/<its path>` | the entry (`index.html` or first `.html`) |

- A multi-file app is stored as real files, not as the `lumoAppFiles` JSON; reading builds
  the same JSON back, so `app_files`, `serve`, edits and ZIP export are unchanged. A tree with
  only `source/index.html` reads back as a one-file app. A file path the envelope refuses
  (`:` and other characters Windows forbids) is refused when saving, with the path named.
- `conversationId` is `provenance.origin.chatId`; the "another conversation" check stays.
- Authors: `user` ↔ `user:local`; `assistant` ↔ `agent:assistant` acting `onBehalfOf`
  `user:local` (the chat assistant is not a named Agente; the model id is not known at the
  write call). A canvas created by the assistant is `aiGenerated: generated`.
- The `Canvas` IPC shape stays (`versions[{content, author, at}]`), so the window is untouched.
  `load` fills every version's content (history and comparison need it); `list_for` and
  `list_all` (prompt, Apps page, picker, outputs) fill only the head's content and keep the
  older entries' times and authors with empty content, so a long history costs nothing per
  turn. Old versions' blobs are shared, so `load` of a long history reads each distinct file
  once per version tree.
- `MAX_VERSIONS` is removed (C3). Restore stays "save the old content", which adds a version.
- The ids become UUIDv7 (they were v4). URLs (`cortexapp://localhost/<id>/`) and window
  labels work the same.

### D5. No migration

`chat/canvases/` is neither read nor deleted. Canvases made before this change disappear from
the chat panels, the Resources and Apps pages and the composer picker; their files stay where
they are. Allowed by the project rule (no migrations before the first public release).

### D6. Outputs and the registry

- `outputs.rs` builds canvas entries from the store's manifests: `at` is the head version's
  time and `bytes` the sum of the head tree's file sizes (one tree blob read, no content).
- `cortex-traces::registry` gets `track(config_dir, kind, id)`: a row for a stored artifact,
  `kind` its envelope type, created when the artifact is. The registry keeps measurements only
  (report 09 §6.7): version and hash stay in the manifest, which is sealed, and are not copied
  to `traces.db`, which is not. The lifecycle and the Learning page already act only on skills
  and script tools, so a document row changes nothing there.

### D7. Sync and trials

`chat/artifact-store` is added to what sync carries between devices (files are sealed with
the sync key in transit, as today; `artifact.json` follows the existing newer-wins rule).
`chat/canvases` stays in the list so old files are not tombstoned and deleted on other
devices. Trials (`evals/trial.rs`) do not copy the store, as they did not copy canvases.

### D8. Safety

No new command, no file read outside the data folder, no network call. The model acts only
through the existing `canvas` tool, approved as today. Paths inside the store come from the
envelope's checked types (`ContentPath`, relative, no `..`), and blob paths from hex hashes.

## Risks / Trade-offs

- [The owner's existing canvases vanish from the app] → stated in the proposal and here; the
  files stay on disk.
- [No keychain means no canvases] → the store is locked with the existing message rather than
  written in the clear (D3); the same as the switch on today.
- [Reading a canvas now opens several files (manifest, tree, file blobs)] → small files;
  listing reads only manifests and one tree per artifact; measured by the existing perf test.
- [A failed sync conflict on `artifact.json` keeps the newer manifest and drops the other
  side's versions] → the blobs of both sides are kept, so nothing is lost on disk; merging two
  heads is the envelope's job when sync learns it (R10).

## Open Questions

(none)
