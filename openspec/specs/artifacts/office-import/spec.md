# artifacts/office-import Specification

## Purpose

Defines how a Word, PowerPoint or Excel file becomes a Cortex artifact (DOCX to a document, PPTX to a Marp deck, XLSX to a sheet): what carries over, what is left out and how the person is told, the limits and refusals that keep an untrusted file safe to parse, and where the original is kept.

## Requirements

### Requirement: A Word file is imported as a document
Cortex SHALL import a `.docx` file as a new Documento (type `document`, Markdown source) whose Markdown keeps the file's headings as heading levels, its bullet and numbered lists with their nesting, its tables with the first row as the header, its links, its bold, italic and strikethrough text, and the PNG, JPEG, GIF and WebP images stored in the file, embedded in the Markdown.

#### Scenario: A rich Word file
- **WHEN** a Word file with two heading levels, a paragraph with bold, italic and a link, a bullet list with a nested item, a numbered list and a two-column table is imported
- **THEN** a document artifact is created whose Markdown has `# ` and `## ` headings, `**bold**`, `*italic*`, the link as `[text](address)`, list items at two depths, a numbered list and a table whose first row is the header

#### Scenario: Round trip through the Word export
- **WHEN** a document is exported to Word by Cortex and that file is imported again
- **THEN** the new document has the same headings, list items, table cells, links and marked words as the first

#### Scenario: An embedded image
- **WHEN** a Word file holding a PNG image is imported
- **THEN** the document's Markdown shows that image as a `data:image/png` image with the picture's description as its text

### Requirement: A PowerPoint file is imported as a presentation
Cortex SHALL import a `.pptx` file as a new Apresentação (type `slides`, Marp Markdown source starting with `marp: true`), one slide for each slide of the file in its order, with each slide's title as a heading, its text with bullet levels as lists, its tables, its images embedded, and its speaker notes as an HTML comment.

#### Scenario: Three slides
- **WHEN** a PowerPoint file with a title slide and two slides of bullets, the second with speaker notes, is imported
- **THEN** a presentation artifact is created with three slides in that order, the first title as `# ` and the others as `## `, the bullets as list items, and the notes inside `<!--` `-->` on the third slide

### Requirement: An Excel file is imported as a sheet
Cortex SHALL import a `.xlsx` file as a new Folha (type `sheet`, CSV source), one `## Sheet:` block per worksheet that has values, in the workbook's order, with each cell's last saved value; formulas SHALL NOT be evaluated and SHALL be imported as their values.

#### Scenario: Two worksheets
- **WHEN** a workbook with the sheets "Budget" and "Notes" is imported
- **THEN** a sheet artifact is created whose content has a `## Sheet: Budget` block and a `## Sheet: Notes` block with their cells as CSV

#### Scenario: A formula
- **WHEN** a cell holds a formula whose saved value is 1550
- **THEN** the cell reads 1550 and the import report counts one formula imported as its value

### Requirement: The original file is kept with the artifact
Importing SHALL keep the original file, unchanged, in the artifact store's blobs, sealed like the rest of the store, and SHALL name it in the envelope's `provenance.sources` with `kind` `file`, `ref` `upload:<file name>` and the file's hash; editing the artifact SHALL keep that record; deleting the artifact SHALL remove the original unless another artifact names the same file.

#### Scenario: Original kept
- **WHEN** a Word file is imported
- **THEN** the envelope's `provenance.sources` names `upload:<its name>` with the hash of its bytes, and the store returns those exact bytes for it

#### Scenario: Deleting removes the original
- **WHEN** the imported document is deleted from the gallery
- **THEN** the original's blob is no longer on the disk

### Requirement: The import says what it did not bring
After an import the window SHALL say that the file was imported and, when anything was left out (comments, footnotes, headers and footers, tracked changes, linked or unusable images, charts and embedded objects, macros, formulas, parts past the limits), list each in a whole sentence, and SHALL say that the original file is kept with the artifact.

#### Scenario: A Word file with comments
- **WHEN** a Word file with two comments and a header is imported
- **THEN** the window says "2 comments were not imported." and "Headers and footers were not imported."

#### Scenario: Formulas and macros
- **WHEN** a workbook with three formulas and a macro is imported
- **THEN** the window says "3 formulas were imported as their values." and that the macros were not imported and never run

### Requirement: Untrusted files are read under limits
An imported file SHALL be refused, with nothing created, when it or its package exceeds the import limits: 50 MiB for the file, 5 000 entries, 64 MiB for one part and 256 MiB for all parts decompressed, and a ratio of 200 to 1 for a part over 1 MiB. Sizes SHALL be counted while decompressing, not taken from the package's headers.

#### Scenario: A zip bomb
- **WHEN** a `.docx` whose `word/document.xml` decompresses from a few kilobytes to 20 MiB is imported
- **THEN** the import is refused and no artifact is created

#### Scenario: A huge file
- **WHEN** a file of 51 MiB is imported
- **THEN** the import is refused before the package is read

### Requirement: Hostile XML and protected files are refused
An imported file SHALL be refused, with nothing created, when a part's XML holds a document type declaration, or when it is a password-protected or old binary Office file.

#### Scenario: An external entity
- **WHEN** a part of the file declares `<!DOCTYPE … [<!ENTITY x SYSTEM "file:///etc/passwd">]>`
- **THEN** the import is refused and nothing is read from that address

#### Scenario: A password-protected file
- **WHEN** an encrypted Word file (an OLE compound file) is imported
- **THEN** the import is refused with a message saying the file is protected or in an old format

### Requirement: Importing fetches nothing and runs nothing
Importing SHALL NOT follow a relationship that points outside the file, download an image, or run a macro or embedded object; a link SHALL be kept as its address; a linked image SHALL be reported, not fetched; macro-enabled files (`.docm`, `.pptm`, `.xlsm`) SHALL NOT be accepted.

#### Scenario: A linked image
- **WHEN** a Word file has an image linked to `https://example.com/a.png`
- **THEN** no request is made and the report counts one image that links to the internet

#### Scenario: Macros
- **WHEN** a `.docx` holds a `vbaProject.bin` part
- **THEN** the document is imported without it and the window says the macros were not imported and never run

### Requirement: Imports start from the gallery and the chat
The gallery's "Create something new" row SHALL offer an "Import a file" tile, which imports the chosen `.docx`, `.pptx` or `.xlsx` and opens the new artifact in the panel. A `.docx`, `.pptx` or `.xlsx` dropped on or attached to a chat's message box SHALL ask whether to attach it as text or import it; importing SHALL make the artifact part of that chat and open it in the chat's panel.

#### Scenario: Importing from the gallery
- **WHEN** the person chooses the "Import a file" tile and picks `budget.xlsx`
- **THEN** a sheet artifact is created, opened in the panel beside the gallery, and its card says "Imported from budget.xlsx"

#### Scenario: Dropping on a chat
- **WHEN** the person drops `plan.docx` on the message box of an open chat and chooses Import
- **THEN** a document artifact is created with that chat as its origin and opens in the chat's side panel

#### Scenario: Attaching as text
- **WHEN** the person drops `plan.docx` and chooses Attach as text
- **THEN** the file is attached to the message as its text, as before, and no artifact is created

### Requirement: The import's text is translated
Every text the import shows SHALL be a whole sentence in the five interface languages, with counts in each language's plural forms.

#### Scenario: Portuguese
- **WHEN** the interface is in European Portuguese and an import left out two comments
- **THEN** the window says "2 comentários não foram importados."
