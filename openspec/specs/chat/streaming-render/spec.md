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

### Requirement: Streamed text is revealed at a steady pace
While an answer streams, the interface SHALL show the received text by whole words (whole lines inside a code block), each word at most 250 ms after it arrived whole (the start of a word whose end is late waits for it, at most 500 ms), spreading bursts over the frames that follow. When the stream ends, what is left SHALL show within 150 ms. More than 2000 characters behind SHALL show at once. With Animations off, text SHALL show as it arrives.

#### Scenario: A cloud model sending bursts
- **WHEN** 100 characters arrive every 300 ms
- **THEN** each burst shows over the next frames, word by word, and no whole word waits more than 250 ms

#### Scenario: A local model at 30 tokens a second
- **WHEN** tokens arrive one at a time at 30 per second
- **THEN** the text shows a word or two at a time and keeps up within 250 ms

### Requirement: New text fades in without flicker
New text SHALL fade in by opacity only, and a fade SHALL continue where it was when its block is drawn again. Plain text added to a paragraph SHALL be appended without converting the Markdown again. There SHALL be no blinking caret; when the model pauses more than 800 ms mid-answer, a quiet dot SHALL show after the text until more arrives.

#### Scenario: A word arrives in the middle of a paragraph
- **WHEN** plain words arrive at the end of a streaming paragraph
- **THEN** no Markdown conversion runs for that frame and the words fade in

#### Scenario: The model pauses
- **WHEN** no text arrives for one second while the turn runs
- **THEN** a dot shows after the last word, and it goes when text arrives again

### Requirement: Half-written Markdown is not shown raw
While it streams, the last block SHALL be healed before it is converted: an open `**`, `*`, `__`, `_`, `~~` or inline code span SHALL be closed, a half-written link SHALL show only its text, and a half-written image SHALL not show. `snake_case` and arithmetic SHALL be left as they are.

#### Scenario: Bold being written
- **WHEN** the last block so far is "This is **impor"
- **THEN** "impor" shows in bold, not with asterisks

#### Scenario: A link being written
- **WHEN** the last block so far ends with "[the docs](https://exa"
- **THEN** "the docs" shows as text, without the brackets or the address

### Requirement: Following the answer never fights the reader
The chat SHALL follow the end of a streaming answer only while the person is at the bottom: a scroll up by wheel, key or bar SHALL stop it at once, and it SHALL resume when they return within 80 px of the bottom. It SHALL NOT scroll while text in the chat is selected.

#### Scenario: Scrolling up a little
- **WHEN** the person scrolls up 40 px with the wheel while an answer streams
- **THEN** the view stays where they put it

### Requirement: Screen readers hear when an answer is ready
The streaming answer SHALL carry `aria-busy="true"`, its text SHALL NOT be announced as it streams, and when the turn ends a polite status SHALL announce "Answer ready" in the interface language.

#### Scenario: Answer finishes
- **WHEN** a streamed answer finishes
- **THEN** a screen reader hears "Resposta pronta" once, in Portuguese

### Requirement: A thought is named once
A group of activity whose only step is a thought SHALL show its title ("Thinking", or "Thought for 4 s") and the thought's text, without a second title for the step; while a thought or a running step is in view, the status line below SHALL NOT repeat it. A line in an answer that is a tool call written as text ("[called tool … with …]") SHALL NOT be shown.

#### Scenario: A reasoning model thinks, then answers
- **WHEN** the model thinks for 4 s and then answers
- **THEN** "Thinking" shows once while it thinks, and "Thought for 4s" once after
