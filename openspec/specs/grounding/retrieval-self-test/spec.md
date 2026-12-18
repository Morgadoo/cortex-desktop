# grounding/retrieval-self-test Specification

## Purpose

A self-test that measures how well a library's search finds its own sections, using the documents' headings as questions.

## Requirements

### Requirement: Questions come from a library's own headings
The retrieval self-test SHALL build its questions from the Markdown headings of a library's documents, never from lines inside code blocks. Each heading SHALL be cut out of the text before the text is split into passages, and its answer SHALL be the passages that hold its section.

#### Scenario: Code is not a heading
- **WHEN** a code block holds the line "# not a heading"
- **THEN** that line stays text and is no question

#### Scenario: The heading is never in its answer
- **WHEN** a document has the heading "Contratos de arrendamento urbano" over a long section
- **THEN** the test asks that heading, no passage of the test contains it, and its answer is the passages of that section

### Requirement: Only telling headings are questions
A heading SHALL be a question only when it has at least 3 words outside a stop list of generic section names in English, Portuguese, Spanish, French, German and Arabic, when its section has at least 200 characters, and when no other heading of the library has the same text.

#### Scenario: Generic and short headings
- **WHEN** a document has the headings "Notas", "Notas de rodapé" and "Introdução" and a section of one line
- **THEN** none of them is a question

### Requirement: The self-test scores the search pipeline against a baseline
The self-test SHALL report R@1, R@10 and MRR in percent for words alone (BM25), for meaning alone when semantic search is on, and for library search as it runs (words and meaning fused as library search fuses them, then reranked when the reranker runs). It SHALL use the same fusion function and pool sizes as library search.

#### Scenario: The arithmetic
- **WHEN** four questions find their first right passage at ranks 1, 2, none and 10
- **THEN** R@1 is 25, R@10 is 75 and MRR is 40

### Requirement: The self-test runs on this computer and keeps only numbers
The self-test SHALL call an embedding model or a reranker only when it runs on this computer (built in, or at a local address); others SHALL be left out of the test and never called. The result kept for a library SHALL hold numbers, the embedding model's name and the date, and never a heading or a passage.

#### Scenario: Models on another computer
- **WHEN** semantic search and the reranker are set to a server on another computer
- **THEN** the self-test scores words alone, makes no call to either server, and says that it tested words alone

### Requirement: A library shows its self-test under advanced details
With "Mostrar opções avançadas" on, a library SHALL show "Detalhes avançados" with "Testar a pesquisa". The result SHALL say in one sentence how often search finds the right section among the first 10 and over how many headings, with words alone beside it and the date. A library with fewer than 20 usable headings SHALL show, instead of the button, a sentence with its count and the minimum.

#### Scenario: A library with enough headings
- **WHEN** the person opens a library's advanced details and presses "Testar a pesquisa"
- **THEN** it shows "Encontra a secção certa nos 10 primeiros em X% dos casos (N títulos)", the words-alone result and the date, and shows them again the next time

#### Scenario: Too few headings
- **WHEN** a library of PDFs without headings is opened
- **THEN** no button is shown, and a sentence says how many headings it has and that the test needs 20

### Requirement: Library text keeps its line breaks
Text added to a library SHALL keep its line breaks, with whitespace collapsed within each line and at most one blank line in a row, so headings, lists and tables keep their shape.

#### Scenario: A Word document
- **WHEN** a Word document with a title paragraph and a body paragraph is added
- **THEN** its stored text has the title and the body on separate lines

### Requirement: The project's reports are the developer fixture
The repository SHALL test the self-test on its own `docs/reports` Markdown: words alone in `cargo test`, and the full pipeline with the real built-in models in a test ignored by default and run by `scripts/retrieval-self-test.sh`, which prints the scores, the margin's measurements and the scores of 8-bit vectors.

#### Scenario: A model change
- **WHEN** a developer runs `scripts/retrieval-self-test.sh` with the models downloaded
- **THEN** it prints R@1, R@10 and MRR for words alone, meaning alone and search, the margin's AUC and accuracy by third, the cost and saving of skipping the reranker in the top third, and meaning alone with 8-bit vectors

### Requirement: A sure first result skips the reranker
When the setting "skip the reranker when the search is sure" is on (the default), library search SHALL not call the reranker when the embedding model is harrier and meaning's first result leads its second by at least the measured margin; the fused order SHALL stand. Other embedding models SHALL always be reranked. The self-test SHALL follow the same rule.

#### Scenario: Setting on, sure result
- **WHEN** harrier's first result leads by a wide margin and the setting is on
- **THEN** the reranker is not called and the fused order is the answer

#### Scenario: Setting off
- **WHEN** the setting is off
- **THEN** the reranker runs as before
