# chat/streaming-render Specification

## Purpose

Defines how an answer is drawn while it streams in a chat: which parts of the window are redrawn on each frame, which are left alone, and what the user sees when the answer ends.

## Requirements

### Requirement: The sidebar is not rebuilt while an answer streams
While an answer streams, the sidebar SHALL be re-rendered only when something it shows changes, such as a turn starting or ending, the chat list, the current view or the pillar in use.

#### Scenario: One long answer
- **WHEN** a single answer of 20,000 characters streams with nothing else happening
- **THEN** the sidebar is rendered at most twice during that answer, once when it starts and once when it ends

#### Scenario: Another chat starts while one streams
- **WHEN** a second chat starts a turn while the first is streaming
- **THEN** the sidebar is rendered and shows both chats as running

### Requirement: Finished Markdown blocks are not redrawn
While a text part streams, the interface SHALL convert again only the Markdown blocks whose source text changed since the previous frame, which is normally only the last block.

#### Scenario: Text appended to the last paragraph
- **WHEN** new characters arrive at the end of a streaming answer that has several earlier blocks
- **THEN** only the last block is converted again and the earlier blocks keep their existing elements

#### Scenario: A later line changes an earlier block
- **WHEN** a streamed line turns the previous block into part of a larger block, such as a new item continuing a list
- **THEN** that block is redrawn and its content is correct

#### Scenario: An open code block
- **WHEN** a fenced code block has started but not closed
- **THEN** it is drawn as one code block up to the end of the text and is not split

### Requirement: Render time does not grow with answer length
Per-frame render time while streaming SHALL stay within the budget in `docs/performance.md`, and SHALL NOT grow with the length of the answer beyond the growth ratio stated there.

#### Scenario: 20,000-character replay
- **WHEN** the measurement replay streams 20,000 characters
- **THEN** frame time p95 is within the budget and the last quarter's p95 is at most the stated multiple of the first quarter's p95

### Requirement: The streamed and final answers match
When a turn ends, the chat SHALL show the answer rendered in full from the saved conversation, with the same content the stream showed.

#### Scenario: Answer finishes
- **WHEN** a streamed answer finishes
- **THEN** the transcript shows the saved answer rendered from its full text, including links defined at its end

### Requirement: Interface translation skips streamed text
Interface translation SHALL NOT process the text of a streaming answer, and SHALL process only interface nodes that were newly added on a frame.

#### Scenario: Streaming in Portuguese
- **WHEN** the interface language is Portuguese and an answer streams
- **THEN** no node inside the answer's text is passed to translation, and interface labels in the live turn such as the status line are still shown translated

### Requirement: A running turn's steps are drawn once
While a turn runs, the chat SHALL draw each of its steps once. When the chat is opened, or opened again, during a turn whose finished steps are already saved, those steps SHALL be drawn by the live reply only; when the turn ends, the saved conversation SHALL be drawn in full.

#### Scenario: Back to a chat during a run
- **WHEN** the person opens the agent's page during a turn and comes back to the chat while the turn waits for an approval
- **THEN** the agent's messages of that turn show once, and after the turn ends the whole answer shows once
