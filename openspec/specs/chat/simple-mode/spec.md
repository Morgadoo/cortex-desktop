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

### Requirement: Long writing shows how far it is
While the model writes a call that carries code, a page or a file, the status line of the reply SHALL say what is being written and, from five lines on, how many lines are written so far. The page SHALL receive the count only, not the text. A provider that sends its calls whole SHALL show the line without a count.

#### Scenario: A game being written
- **WHEN** the model has written 312 lines of a code run's program
- **THEN** the status line reads "A escrever código… · 312 linhas" and the number grows while the model writes

#### Scenario: A short call
- **WHEN** the model writes a call with one line of text
- **THEN** the status line shows no count

### Requirement: A code run is one line that opens
A code run SHALL show one row with what ran, its number of lines and how it ended, and SHALL show the code when the person opens the row. With advanced options off the row SHALL start closed, also while the code runs; with advanced options on it SHALL be open while the code runs. What the code printed, its pictures and its files SHALL be visible without opening the row.

#### Scenario: 528 lines in simple mode
- **WHEN** advanced options are off and the model runs a program of 528 lines
- **THEN** the chat shows one row with "528 linhas" and none of the code, and a click on it shows the code

#### Scenario: Advanced options on
- **WHEN** advanced options are on and a program is running
- **THEN** its code is open

### Requirement: A plan claims only what the model reported
The plan SHALL tick the steps the model reported as done. It SHALL mark a current step only while the model has reported at least one step as done and no more than four calls have finished since the last update of the plan. Until a step is done, the plan SHALL give its number of steps, not a count of done ones.

#### Scenario: A plan nobody updates
- **WHEN** the model writes a plan of six steps with the first one in progress, and then writes and tests files without updating it
- **THEN** the plan reads "Plano · 6 passos" and marks no step as the current one

#### Scenario: A plan kept up to date
- **WHEN** the model reports two of six steps done and the third in progress
- **THEN** the plan reads "2 de 6 concluídos" and marks the third step

#### Scenario: A plan left behind
- **WHEN** five calls have finished since the last update of the plan
- **THEN** no step is marked as the current one, and the done steps stay ticked

### Requirement: The plan is listed once
A reply SHALL show the plan's list under its latest plan update only, with earlier updates as one line each. While the reply runs, one line above the chat SHALL show the plan's state and open the same list, and the pinned question of that reply SHALL NOT be shown with it.

#### Scenario: A running reply with a plan
- **WHEN** a reply with a plan is running and the person did not open the line above the chat
- **THEN** the list of steps is on the page once

### Requirement: Internal tool names stay out of the way
A look-up of tools, where it is shown (change `plain-steps`), SHALL be one line without the names of the tools found. The names SHALL stay in the step's details.

#### Scenario: Looking for a way to write files
- **WHEN** advanced options are on and the model looks for tools and finds eight
- **THEN** the step reads "Encontrou ferramentas" and lists none of them until its details are opened

### Requirement: A command shows what it ran and what it printed
A finished command SHALL show the command, what it printed and, when it failed or was stopped by its time limit, that it did. Its raw input and result SHALL be shown only with advanced options on. A command that printed nothing SHALL say so.

#### Scenario: A command that worked
- **WHEN** advanced options are off and `sh report.sh` ended well after printing "Report ready."
- **THEN** the step shows `sh report.sh` and "Report ready.", and no JSON

#### Scenario: A command that failed
- **WHEN** a command ended with exit code 2
- **THEN** the step says that it failed and shows what it printed

### Requirement: One step has one title
A run of activity with a single step SHALL show that step's title once.

#### Scenario: One command
- **WHEN** a finished reply ran one command
- **THEN** its line reads "Executou um comando" with the command, and opening it shows the output without repeating the title

### Requirement: What a reply made is in view when it ends
When a reply that made or changed something to open (an app, a document, a sheet, slides or a picture) ends well, or a chat opens on such a reply, the top of the last such card SHALL be in view, unless it is open beside the chat. The view SHALL NOT move for a person who scrolled away, and SHALL NOT return to the card after the person moved the view.

#### Scenario: A game that is ready
- **WHEN** a reply that made an app ends with two paragraphs of text and the person is following it
- **THEN** the app's card is in view from its top, with the text under it

#### Scenario: Reading something else
- **WHEN** the person scrolled up before the reply ended
- **THEN** the view stays where the person left it

#### Scenario: Reading on
- **WHEN** the person scrolls down from the app to the text and writes a message of several lines
- **THEN** the view does not return to the app

#### Scenario: The panel closes
- **WHEN** an app that the reply changed was open beside the chat and the person closes the panel without having scrolled
- **THEN** the app's card is in view in the chat

### Requirement: The chat stays readable beside an open app
In a window narrower than 1200 px, the sidebar SHALL fold to its icons while something is open beside the chat, and SHALL return when it closes. A sidebar that the person opens meanwhile SHALL stay open.

#### Scenario: A window of 1024 px
- **WHEN** an app opens beside the chat in a window of 1024 px
- **THEN** the sidebar shows its icons only, and closing the app brings the sidebar back

### Requirement: Cortex's own preparation is not a step of the reply
With advanced options off, a reply SHALL NOT show the calls that only prepare Cortex's own work: looking for tools or putting them away, checking or folding the context, and reading back a saved result. While one of them runs, the live line SHALL say that Cortex is thinking or working. With advanced options on, every call SHALL show.

#### Scenario: A reply that only looked for tools
- **WHEN** advanced options are off and the model looked for tools and then answered in text
- **THEN** the reply shows its text and no line of steps

#### Scenario: Preparation between two searches
- **WHEN** the model searched the web, read a saved result and searched again
- **THEN** one line counts the two searches

#### Scenario: Turning advanced options on
- **WHEN** the person turns advanced options on in that chat
- **THEN** the line of the look-up shows, with its input and result

### Requirement: A step says what is happening in everyday words
Every tool of the app SHALL have a translated name for what it is doing and another for what it did, and a step SHALL use the first only while it runs. A line SHALL NOT show a tool's stored name, and SHALL NOT count "tool calls".

#### Scenario: A page being read
- **WHEN** the model reads a web page
- **THEN** the line says "A ler uma página da Web" while it waits and "Leu uma página da Web" after

#### Scenario: Several kinds of step
- **WHEN** a finished reply searched twice, read three pages and used two other tools
- **THEN** its line names the searches and the pages, and "mais 2 passos"

#### Scenario: A program
- **WHEN** the model ran a Python program with advanced options off
- **THEN** its row says "Executou código", with "Python" and the number of lines as details

### Requirement: Raw input and results are an advanced detail
With advanced options off, a step SHALL NOT offer its raw input and result. A step that failed SHALL still show why.

#### Scenario: A page that did not open
- **WHEN** advanced options are off and reading a page failed
- **THEN** opening the step shows the error and not the call's input

### Requirement: A line that opens has something to show
A step with nothing under it SHALL be a line without an arrow and without a focus stop.

#### Scenario: One search with no sources kept
- **WHEN** a finished reply has a single step whose result has nothing to show
- **THEN** its line has the step's icon and is not a control
