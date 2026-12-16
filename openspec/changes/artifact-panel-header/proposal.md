# Proposal: artifact-panel-header

## Why

Roadmap phase **R2 (Artefactos)**, package R2.13. Report 09 §9.3 ("Painel lateral") asks for one
header for every artifact type and for the model's changes to be visible, with "Aceitar" and
"Desfazer"; §2.4 lists what is missing today: only apps open in the side panel, each card has its
own buttons, a model edit shows only in a card, Mermaid diagrams and generated images have no
identity, versions or history (point 2), and the panel texts are partly untranslated (point 15;
"Versão 2 of 2", "1 line added, 1 line removed" in Portuguese). R2.11 put canvases in the artifact
store and R1.5 gave the model targeted edits, so a model edit is now a version that can be shown
and undone.

## What Changes

- **One artifact panel for every type.** Documents, sheets, apps, diagrams, code and images open
  in the side panel with the same header: title, type label, "Versão N de M" (opens the
  history), a Ver/Fonte switch (shown only where a type has two views), and an **Exportar** menu
  with what each type exports today. The menu is a data-driven list per type, so later packages
  (R2.15 Word/PDF, R2.16 slides) add entries without touching the header.
- **The model's changes are reviewed in the panel.** When the model changes an existing artifact
  during the live turn, the panel opens in the changes view (added and removed lines) with
  **Aceitar** (keep it, close the review) and **Desfazer** (restore the version before the change
  as a new version; history is never deleted).
- **Restore is a store operation.** A new command restores any version as a new version, by
  copying that version's files, so it works for binary types (images) as well as text.
- **Image, Diagram and Code become artifacts in the store**, with the envelope types that
  already exist (`image`, `diagram`, `code`):
  - the `canvas` tool accepts `kind: diagram` (Mermaid source, `source/diagram.mmd`) and
    `kind: code` (one source file, `source/code.<ext>` from a `language`), with the same edits,
    history and review as documents;
  - each image `generate_image` makes is also saved as an Image artifact (`source/image.<ext>`),
    with the chat as origin, and opens in the panel with the same header.
- **Translations.** The panel's and history's strings are written as whole sentences with a
  form per count ("1 line added, 2 lines removed"), and the page's template matching prefers
  the most specific template, so "Version {0} of {1}" is no longer caught by "Version {0}".
  New strings in the five languages.

## Capabilities

### New Capabilities

- `artifacts/panel`: the artifact side panel's common header, the review of the model's
  changes, and which artifact types open there.

### Modified Capabilities

None (the store and canvas-edit requirements are unchanged; new canvas kinds are covered by
`artifacts/panel`).

## Impact

- Webview: `webview/pages/app/canvas/` (new `artifact-model.ts`, `artifact-panel.ts`,
  `changes.ts`; `canvas.ts`, `sheet.ts`, `outputs.ts` open the panel), `chat/coderun.ts` (image
  card opens the panel), `core/i18n.ts` (template order).
- Rust: `toolkit/canvas.rs` and `toolkit/canvas/stored.rs` (kinds, restore, image creation,
  serving image versions), `turn/builtins/schemas.rs` (`canvas` kinds and `language`),
  `multimedia/media.rs` (image artifacts), `commands/canvases_commands.rs`
  (`chat_restore_canvas`), `commands/exports_commands.rs` (export per type),
  `toolkit/outputs.rs` (one line: image artifacts are not listed twice).
- Strings in `src-tauri/i18n/{catalog,pt,es,fr,de,ar}.json`.
- No change to the envelope or the store's format; no migration (project rule).

## Out of scope

- The gallery "Artefactos" and the "Criar" menu (R2.12); the document editor with formatting
  (R2.14); Word and PDF export (R2.15); slides as a type (R2.16).
- Editing the title in the header, "Partilhar" for types other than apps, "Pedir alteração" on a
  selection (report 09 §9.3): later packages.
- Turning Mermaid blocks inside an answer into artifacts automatically: they stay as they are;
  a diagram the person keeps is made with the `canvas` tool.
- Image versions from an edit with `reference`: each generated image is a new artifact.
- Simple/advanced split of the history (report 09 §9.5): the panel shows the full history.
