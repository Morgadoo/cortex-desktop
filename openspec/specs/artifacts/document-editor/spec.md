# artifacts/document-editor Specification

## Purpose

Defines how a person edits a document artifact with formatting, without writing Markdown: the editor frame, its toolbar and shortcuts, what a Markdown round trip keeps and normalises, and how saving makes one version.

## Requirements

### Requirement: A document is edited with formatting, without typing Markdown
The artifact panel SHALL offer "Edit" for Document artifacts, opening the current version in a formatting editor with a toolbar for bold, italic, strikethrough, inline code, headings 1 to 3, bulleted, numbered and check lists, quote, code block, link, table and horizontal line, and SHALL apply the same formats with keyboard shortcuts (Ctrl or ⌘ with B, I and K among them), showing the formatted text rather than Markdown marks.

#### Scenario: Making a heading and bold text from the toolbar
- **WHEN** the person puts the cursor in a paragraph and chooses "Heading 2", then selects a word and chooses "Bold"
- **THEN** the editor shows the paragraph as a heading and the word in bold, and the draft's Markdown has `## ` before the heading and `**` around the word

#### Scenario: Shortcut
- **WHEN** the person selects a word and presses Ctrl+I (⌘I on macOS)
- **THEN** the word is italic and the "Italic" button shows as active

#### Scenario: The card's Edit opens the editor
- **WHEN** the person chooses "Edit" on a document card in the conversation
- **THEN** the document opens in the side panel in the formatting editor

### Requirement: Markdown stays the stored source
The editor SHALL load the document from its Markdown and SHALL save Markdown; a document's structure (headings, paragraphs, bold, italic, strikethrough, code, code blocks with their language, lists with nesting and check boxes, quotes, links, images, horizontal rules, tables) SHALL survive loading and saving, and front matter SHALL be kept unchanged.

#### Scenario: Round trip of a rich document
- **WHEN** a document with headings, nested and check lists, a quote, a fenced code block with a language, a table, a link and an image is opened in the editor and saved after one change
- **THEN** the saved Markdown renders to the same structure as before plus that change

### Requirement: The editor warns before changing parts it cannot keep
The editor SHALL warn, before any edit, when the document holds parts it would change (such as raw HTML), and SHALL let the person edit the Markdown source instead.

#### Scenario: A document with raw HTML
- **WHEN** a document containing an HTML tag is opened in the editor
- **THEN** a notice says that some parts change when edited here and offers the source

#### Scenario: Source while editing
- **WHEN** the person switches the header to Source while editing
- **THEN** the Markdown of the current draft, including the formatting just made, is shown in an editable text area, and switching back keeps the edits made there

### Requirement: Saving makes one version by the person
Saving from the editor SHALL add exactly one version to the artifact, authored by the person, through the artifact store, and the model SHALL see it on its next reply; closing the editor without a change SHALL add no version; the model's targeted edits SHALL keep working on the saved Markdown.

#### Scenario: Save
- **WHEN** a document has two versions and the person makes text bold in the editor and saves
- **THEN** the document has three versions, the third authored by the person, and its history and Source show the Markdown with the bold text

#### Scenario: Nothing changed
- **WHEN** the person opens the editor and saves or cancels without changing anything
- **THEN** no version is added

#### Scenario: The model edited the document meanwhile
- **WHEN** the model saves a new version of a document while the person is editing it, and the person then saves
- **THEN** the person's draft becomes the newest version, the model's version stays in the history, and the person is told so

#### Scenario: A targeted edit after a save from the editor
- **WHEN** the model replaces a sentence of a document last saved from the editor with a targeted edit
- **THEN** the edit applies to the saved Markdown and makes one new version

### Requirement: The editor is isolated and offline
The editor's code SHALL run in a sandboxed frame with no access to the app's commands and no network: its code SHALL come only from the application's own files, it SHALL load no remote resource, and it SHALL exchange with the window only the document's Markdown, command names, link addresses with an `http`, `https` or `mailto` scheme, and colours.

#### Scenario: Editing offline
- **WHEN** the computer has no network and the person edits a document
- **THEN** the editor loads and saves normally

#### Scenario: A remote image in the document
- **WHEN** a document has an image whose address is on the Internet and is opened in the editor
- **THEN** no request is made to that address, and the image's Markdown is kept when saving

### Requirement: The editor's texts are translated
Every text of the editor shown by the app (toolbar names, Edit, Save, Cancel, the link box, notices and messages) SHALL be available in the five interface languages, the European Portuguese text addressing the person as "tu".

#### Scenario: Portuguese
- **WHEN** the interface language is Portuguese and the person opens the editor
- **THEN** the toolbar's names, "Guardar" and "Cancelar" are in Portuguese
