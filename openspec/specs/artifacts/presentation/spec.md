# artifacts/presentation Specification

## Purpose

Defines presentations as an artifact type: Marp Markdown as the source, how it is split into slides, how slides are shown and presented full screen, and how a presentation is exported to PDF and Markdown.

## Requirements

### Requirement: A presentation is an artifact written in Marp Markdown
The `canvas` tool SHALL create a presentation from Marp Markdown when given `kind: slides`, keep it in the artifact store as an artifact of type `slides` whose source is `source/slides.md` (format `marp`, media type `text/markdown`) with the chat as its origin, and SHALL change it with the same targeted edits and versions as a document.

#### Scenario: Creating a presentation
- **WHEN** the model creates a canvas with `kind: slides` and a four-slide Marp deck
- **THEN** the store holds a `slides` artifact with one version whose `source/slides.md` is that Markdown

#### Scenario: A targeted edit on a slide
- **WHEN** the model sends an edit replacing a title that occurs once in the deck
- **THEN** the artifact has one more version, authored by the assistant, that differs only in that title

#### Scenario: The model sees the deck
- **WHEN** a chat has a presentation
- **THEN** the system prompt lists it with kind `slides` and its current Markdown

### Requirement: Slides are split as Marp splits them
A deck's slides SHALL be the parts of its Markdown, after any front matter, separated by top-level thematic breaks (`---`, `***`, `___`); a break inside a code block or a list, or a `---` that underlines a line of text, SHALL NOT start a slide; HTML comments SHALL NOT be slide text; an empty deck SHALL be one empty slide.

#### Scenario: Four slides
- **WHEN** a deck has front matter and three top-level `---` lines between four slides
- **THEN** it has four slides, and the first does not contain the front matter

#### Scenario: A rule in a code block
- **WHEN** a slide holds a fenced code block containing a `---` line
- **THEN** the code block stays on one slide

### Requirement: A presentation opens in the panel slide by slide
The panel SHALL show a presentation with the common header (type "Presentation", the version, View and Source, the Export menu); View SHALL show one slide at a time with buttons for the previous and next slide and the label "Slide N of M", and Source SHALL show the Markdown.

#### Scenario: Opening a deck
- **WHEN** a four-slide presentation is opened in the panel
- **THEN** the header shows "Presentation", View shows the first slide and the label reads "Slide 1 of 4"

#### Scenario: Next slide
- **WHEN** the person chooses the next-slide button on the last slide
- **THEN** the last slide stays shown

### Requirement: A presentation can be shown full screen
The panel SHALL offer "Present", which shows the slides full screen starting at the slide on view, moves forward with the right arrow, down arrow, Page Down, space or a click and back with the left arrow, up arrow or Page Up, goes to the first and last slide with Home and End, shows the slide number and count, and leaves full screen with Escape.

#### Scenario: Presenting
- **WHEN** the person chooses Present on slide 2 of 4 and presses the right arrow twice
- **THEN** slide 4 is shown full screen with the counter "4 / 4"

#### Scenario: Leaving
- **WHEN** the person presses Escape while presenting
- **THEN** the window leaves full screen and the panel shows the slide that was on screen

### Requirement: A presentation exports to PDF, one page per slide
Cortex SHALL export a presentation to a PDF written by the app itself, with one 16:9 page for each slide holding that slide's text, shrinking a slide's text to fit its page and never continuing a slide onto another page; the deck's background and text colours and its page numbering (`paginate`) SHALL be kept. Characters the PDF's standard fonts cannot show SHALL be replaced and the person told.

#### Scenario: Four slides, four pages
- **WHEN** a four-slide deck is exported to PDF
- **THEN** the PDF has four pages and the text of page 3 holds the third slide's title

#### Scenario: A long slide
- **WHEN** a slide holds forty bullet points
- **THEN** it is still one page of the PDF

### Requirement: A presentation exports to Markdown
Cortex SHALL export a presentation's Marp Markdown to a `.md` file, adding `marp: true` to the front matter when it is not there.

#### Scenario: A deck without the marker
- **WHEN** a deck whose Markdown has no front matter is exported to Markdown
- **THEN** the file starts with a front matter that says `marp: true`, followed by the deck

### Requirement: Presentation exports are recorded
Each export of a presentation SHALL be recorded in its envelope's `exports` (format `pdf` or `markdown`, path `exports/slides.pdf` or `exports/slides.md`, media type, the version it came from, the file's hash) with a sealed copy at that path, replacing an earlier export in the same format; it SHALL start only from the person's choice and be written where they pick; producing it SHALL NOT run another program or fetch anything.

#### Scenario: Export recorded
- **WHEN** a presentation at version 2 is exported to PDF
- **THEN** its envelope has one `pdf` export from version 2, and its folder holds `exports/slides.pdf`

#### Scenario: An edit after the export
- **WHEN** the presentation is edited after the export
- **THEN** the export record stays and is out of date
