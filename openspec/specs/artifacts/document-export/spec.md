# artifacts/document-export Specification

## Purpose

Defines how a document artifact is exported to Word and PDF: what each format keeps, how the export is recorded in the artifact's envelope, and when a recorded export is out of date.

## Requirements

### Requirement: A document exports to Word with its structure
Cortex SHALL export a Documento (an artifact of type `document` with a Markdown source) to a Word file (`.docx`) written by the app itself, keeping its structure as Word structure: headings as Word heading styles, lists as Word numbering with one level per nesting depth, tables as Word tables with a header row, links as hyperlinks, and bold, italic, strikethrough and inline code on the words they mark.

#### Scenario: A rich document
- **WHEN** a document with two heading levels, a paragraph with bold, italic, code and a link, a bullet list with a nested item, a numbered list, a table, a block quote and a code block is exported to Word
- **THEN** the file is a ZIP package with `word/document.xml`, `word/styles.xml` and `word/numbering.xml`
- **AND** `document.xml` has paragraphs in the styles `Heading1` and `Heading2`, list paragraphs with numbering at levels 0 and 1, a table whose first row holds the header cells, a hyperlink to the link's address, and runs that are bold, italic and in a monospace font

#### Scenario: A numbered list starts at its own number
- **WHEN** a document has a numbered list starting at 3
- **THEN** its first item is numbered 3 in the Word file

### Requirement: A document exports to PDF
Cortex SHALL export a Documento to a PDF file written by the app itself, on A4 pages, with the same structures as the Word export laid out as text (headings larger and bold, lists indented with their bullets or numbers, tables with borders, code in a monospace font, clickable links), breaking onto new pages as needed. Characters the PDF's standard fonts cannot show SHALL be replaced, and the person SHALL be told how to keep them.

#### Scenario: The PDF holds the text
- **WHEN** a document whose text includes "Relatório anual" and a table is exported to PDF
- **THEN** the file starts with `%PDF-`
- **AND** the text extracted from it contains "Relatório anual" and the table's cell text

#### Scenario: A long document has several pages
- **WHEN** a document of two hundred paragraphs is exported to PDF
- **THEN** the PDF has more than one page

#### Scenario: Characters outside the fonts
- **WHEN** a document containing Greek or Arabic text is exported to PDF
- **THEN** the export reports how many characters it replaced
- **AND** the window says some characters could not be written and suggests the Word export

### Requirement: Exporting is the person's action and stays on the computer
An export SHALL start only from a person's choice in the window and SHALL be written where the person picks in the system's save dialog. Producing it SHALL NOT run another program, download anything or read any file outside the artifact's own content; an image that is not inside the document is written as its description linked to its address.

#### Scenario: An image at an address
- **WHEN** a document has an image `![Gráfico](https://example.com/g.png)` and is exported
- **THEN** no request is made to that address
- **AND** the export shows "Gráfico" linked to the address

#### Scenario: An image inside the document
- **WHEN** a document has a PNG image as a `data:` URL and is exported to Word
- **THEN** the Word package holds that image under `word/media/`

#### Scenario: Cancelling the dialog
- **WHEN** the person cancels the save dialog
- **THEN** no file is written and no export is recorded

### Requirement: Each export is recorded in the envelope
Each export SHALL add to the artifact's `exports` an entry with the format (`docx` or `pdf`), a path under `exports/` that does not contain the title, the media type, the id of the version it was made from, the SHA-256 of the file and when it was made, and SHALL keep a copy of the file at that path in the artifact's folder, stored like the artifact's other files. Exporting again in the same format SHALL replace that entry and copy, not add another.

#### Scenario: Exporting records the version
- **WHEN** a document at its second version is exported to Word
- **THEN** its envelope has an export with `format` `docx`, `path` `exports/document.docx`, `mediaType` `application/vnd.openxmlformats-officedocument.wordprocessingml.document` and `fromVersion` the second version's id
- **AND** the envelope still validates

#### Scenario: An edit makes the export out of date
- **WHEN** a document is exported to PDF and then edited
- **THEN** the PDF export's `fromVersion` names the version before the edit and differs from the head

#### Scenario: Exporting twice keeps one entry
- **WHEN** a document is exported to Word twice
- **THEN** its envelope has one `docx` export, made from the current head

### Requirement: The artifact panel offers the exports
The Export menu of a document in the artifact panel SHALL list Word and PDF after its other entries, in the person's interface language.

#### Scenario: Exporting from the panel
- **WHEN** the person opens the Export menu of a document in the artifact panel and chooses Word
- **THEN** the save dialog opens with the document's title and the `.docx` extension
- **AND** after saving, the window confirms that the document was saved as Word
