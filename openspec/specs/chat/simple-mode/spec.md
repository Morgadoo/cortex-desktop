# chat/simple-mode Specification

## Purpose

Defines what the chat shows in simple mode ("Mostrar opções avançadas" off) and in advanced mode: the `+` menu, the chat header, the actions under an answer, the conversation's ⋯ menu and the tool activity of an answer, and how its menus answer the keyboard.

## Requirements

### Requirement: The `+` menu shows four entries and "More…" in simple mode
With advanced options off, the composer's `+` menu SHALL show Upload files, Folders, Projects and a Web search switch, then "More…". Choosing "More…" SHALL add the remaining entries of the advanced menu to the open menu. With advanced options on, the menu SHALL show all its entries.

#### Scenario: Opening `+` in simple mode
- **WHEN** advanced options are off and the user opens the `+` menu
- **THEN** it shows Upload files, Folders, Projects, Web search and More…, and nothing else

#### Scenario: Revealing the rest
- **WHEN** the user chooses More…
- **THEN** Recent files, Improve prompt, Skills, Knowledge, Connectors, Libraries, Workflows, Other chats, Canvas, Create an image, Tools and Reset input appear in the same menu and the focus moves to the first of them

#### Scenario: Opening `+` in advanced mode
- **WHEN** advanced options are on and the user opens the `+` menu
- **THEN** it shows its fifteen entries and no More…

#### Scenario: Turning web search off
- **WHEN** the user turns Web search off in the simple menu
- **THEN** messages sent from this composer offer no web search, and Tools ▸ Web search shows off too

### Requirement: The chat header shows the essentials in simple mode
With advanced options off, the chat header SHALL show the title (which opens the conversation menu), a Code session's controls as capability `code/pillar` defines them (Changes and Terminal in the bar, Files in its ⋯ menu), and Share or export (in a Code session, inside ⋯). The token meter, Debug, outline, bookmarks, outputs and pin SHALL show only with advanced options on.

#### Scenario: Header in simple mode
- **WHEN** advanced options are off and a chat with bookmarks and more than two messages is open
- **THEN** the header shows the title and Share or export, and no meter, outline, bookmarks, outputs or pin button

#### Scenario: Header in advanced mode
- **WHEN** advanced options are on
- **THEN** the header shows every element it showed before this change

#### Scenario: A Code session in simple mode
- **WHEN** advanced options are off and a Code session in a git repository is open
- **THEN** the bar shows the folder, the title, Changes, Terminal and ⋯, and ⋯ lists Files and Share or export

### Requirement: An answer shows four actions and ⋯ in simple mode
With advanced options off, the row under a finished answer SHALL show Copy, Regenerate (on the last answer), Good, Bad and ⋯, besides the version switcher and the time. ⋯ SHALL open a menu with labelled entries for the other actions that apply to the answer: fold, bookmark, edit, branch from here, translate, ask about this answer and read aloud. With advanced options on, the row SHALL show every action as an icon.

#### Scenario: Actions in simple mode
- **WHEN** advanced options are off and the last answer is shown
- **THEN** its row shows Copy, Regenerate, Good, Bad and ⋯, and ⋯ lists Bookmark, Edit answer, Translate, Ask about this answer and Read aloud with their names

#### Scenario: Translate from ⋯
- **WHEN** the user chooses Translate in the ⋯ menu and then a language
- **THEN** the translation appears under the answer as it does from the Translate icon

#### Scenario: Actions in advanced mode
- **WHEN** advanced options are on
- **THEN** the row shows every action icon it showed before this change and no ⋯

### Requirement: The conversation menu shows six entries in simple mode
With advanced options off, a conversation's ⋯ menu (from the chat's title or a sidebar row) SHALL show Rename, Pin, Move to project, Share or export, Archive and Delete; Share or export SHALL open a menu with Export as Markdown, Print or save as PDF, Export as image and Copy link. With advanced options on, it SHALL show all its entries. In both modes, a chat that belongs to a project SHALL also show the "Share with the project" switch right after Move to project.

#### Scenario: Conversation menu in simple mode
- **WHEN** advanced options are off and the user opens a conversation's ⋯ menu
- **THEN** it shows Rename, Pin, Move to project, Share or export, Archive and Delete

#### Scenario: Conversation menu in advanced mode
- **WHEN** advanced options are on
- **THEN** it shows every entry it showed before this change, including Export as JSON, Tags and Chat settings

#### Scenario: A chat in a project
- **WHEN** the user opens the ⋯ menu of a chat that belongs to a project, in either mode
- **THEN** "Share with the project" follows Move to project, switched on unless the user turned it off for that chat

### Requirement: A finished answer's tools collapse into one line in simple mode
With advanced options off, every tool call and reasoning step of a finished answer SHALL be drawn as one folded line, at the place of its first activity, that names what was done (for example "2 searches · 1 page") and expands to every step. Text, cards and images of the answer SHALL keep their order. With advanced options on, each run of activity SHALL keep its own line.

#### Scenario: An answer that searched twice around its text
- **WHEN** advanced options are off and a finished answer has a search, some text, another search and a page read, then its answer text
- **THEN** one folded line "2 searches · 1 page" stands before the answer's texts, and opening it shows the three steps

#### Scenario: Advanced mode keeps the runs
- **WHEN** advanced options are on and the same answer is shown
- **THEN** it shows a line before the first text and another before the second

#### Scenario: Switching modes in an open chat
- **WHEN** the user turns advanced options on or off while a chat is open
- **THEN** the chat's header, answer rows and activity lines follow the new mode without reopening it

### Requirement: Menus close with Escape and answer the keyboard
Every popover menu SHALL close on Escape and give the focus back to the control that opened it, without the Escape also acting on the page behind it; the slash menu keeps its own keys. The `+` menu, the conversation menu and its share menu, the header's share menu and an answer's ⋯ menu SHALL put the focus on their first entry when they open; in them, ↓ and ↑ SHALL move through the entries, Home and End SHALL go to the first and last, → SHALL open a submenu and ← SHALL leave it.

#### Scenario: Escape closes the `+` menu
- **WHEN** the `+` menu is open and the user presses Escape
- **THEN** the menu closes and the focus is back on the `+` button

#### Scenario: Moving through the conversation menu
- **WHEN** the user opens the conversation menu and presses ↓ twice and Enter
- **THEN** the third entry, Move to project in simple mode, is chosen

#### Scenario: A `+` submenu from the keyboard
- **WHEN** the focus is on Folders in the `+` menu and the user presses →
- **THEN** the folders submenu opens with the focus on its first entry, and ← brings the focus back to Folders

### Requirement: A project chat's header shows what it uses in both modes
In both simple and advanced mode, the header of a chat in a project SHALL show what the chat uses from the project ("Using: …"), as capability `projects/project-notebook` defines it.

#### Scenario: A project chat in simple mode
- **WHEN** advanced options are off and a chat of a project with instructions is open
- **THEN** the header shows "Using:" with the instructions

#### Scenario: A chat outside any project
- **WHEN** a chat in no project is open
- **THEN** the header shows no "Using:" line

### Requirement: A reasoning model's raw thinking is folded
The raw text of a reasoning step SHALL be drawn closed, under "Show the thinking", in simple and advanced mode, and SHALL open only when the person opens it; a run of only thinking SHALL NOT be opened as the live end of an answer.

#### Scenario: A reasoning model answers
- **WHEN** `local/mistral-5-nano` answers with a long thinking text
- **THEN** the answer shows a folded thinking line, and its text shows only after the person opens it
