# shell/command-palette Specification

## Purpose

One keyboard palette to find any chat, project, agent, page, setting or common action, built locally without network calls.

## Requirements

### Requirement: The palette finds every kind of place and action
The command palette (Ctrl+K, Cmd+K on macOS, rebindable) SHALL find chats (archived ones only for a query), projects, agents, scheduled tasks, pages (the sidebar's pillars, Activity, Scheduled, the Library's tabs, Ligações), every setting, and the actions new chat, new project, new agent, switching Privado, the column width and the theme.

#### Scenario: An agent by name
- **WHEN** the person types "resumo" and an agent is called "Resumo da manhã"
- **THEN** the palette lists that agent under Agents

#### Scenario: A page
- **WHEN** the person types "atividade" in the Portuguese interface
- **THEN** the palette lists the Activity page

#### Scenario: A setting
- **WHEN** the person chooses the setting "Theme" from the palette
- **THEN** Settings opens at Appearance with the Theme row in view

### Requirement: The palette makes no network call
The palette SHALL build its items from what the window already holds and SHALL NOT make a network call; what was said in chats MAY come from the local full-text index.

#### Scenario: No network
- **WHEN** the palette builds, ranks and runs its items
- **THEN** no `fetch` is made

### Requirement: A task runs now from the palette
Each scheduled task SHALL be an item whose Enter runs it now, as the Scheduled page's "Run now" does, and SHALL show "Run now" and its agent's name. A toast SHALL say that the run started; an error SHALL be shown as the Scheduled page shows it. Mod+Enter on the task SHALL open the Scheduled page. An agent's item SHALL open its page on Enter and start a chat with it on Mod+Enter.

#### Scenario: Run now by keyboard
- **WHEN** the person types "correr resumo" in the Portuguese interface and presses Enter on the task
- **THEN** the task runs and a toast says it will appear in the conversations

### Requirement: Results are ranked exact and prefix first, then recent, then fuzzy
Matching SHALL ignore case and accents and SHALL accept the interface language's words as well as English. Exact, prefix and word-start matches SHALL rank first; then items chosen recently from the palette; then items that contain the words or match fuzzily. Results SHALL be grouped in sections of at most five rows, ordered by their best match.

#### Scenario: Prefix before recent
- **WHEN** an item titled "Starter" matches "star" by prefix and a recently chosen item only contains "star"
- **THEN** "Starter" is listed first and the recent item before items that match only fuzzily

### Requirement: An empty palette offers recent and common things
With no text, the palette SHALL show what was chosen recently from it, the pinned chats, the newest chats and a short list of actions, each section with at most five rows (eight actions); it SHALL NOT list settings, projects, agents, tasks or archived chats until the person types. `#tag` SHALL list the chats with that tag.

#### Scenario: Opening Ctrl+K
- **WHEN** the person last chose the task "Morning summary" from the palette and opens it again
- **THEN** "Recent" lists that task first, followed by the pinned chats, the newest chats and the actions

### Requirement: The palette works from the keyboard
↑ and ↓ SHALL move the selection, Enter SHALL run the selected row, Mod+Enter SHALL run its second action when it has one, and Esc SHALL clear the text and, when it is empty, close the palette. A footer SHALL show these keys and the selected row's second action; rows SHALL show their shortcut when one exists.

#### Scenario: Moving and running
- **WHEN** the person presses ↓ twice and Enter
- **THEN** the third row's action runs and the palette closes

#### Scenario: Esc with text
- **WHEN** the field holds text and the person presses Esc
- **THEN** the text is cleared and the palette stays open

### Requirement: The palette is announced to screen readers
The palette's field SHALL be a combobox controlling a list box of options grouped under their section headings, with the selected option as its active descendant. The focus SHALL stay in the dialog while it is open and return where it was when it closes.

#### Scenario: Closing returns the focus
- **WHEN** the person opens the palette from the message box and closes it with Esc
- **THEN** the focus is back in the message box

### Requirement: Switches say what they did
Switching Privado or the theme from the palette SHALL show a toast that says the new state with "Undo", which puts the previous state back.

#### Scenario: Privado from the palette
- **WHEN** Privado is off and the person chooses "Turn Private on"
- **THEN** Privado turns on and a toast offers Undo, which turns it off again

### Requirement: Confidential chats lend nothing
A confidential chat (R5.10) SHALL show its title only on its own chat row, as the sidebar does; its bookmarks SHALL NOT be items and its message hits SHALL show no snippet.

#### Scenario: A bookmark in a confidential chat
- **WHEN** a confidential chat has a bookmarked message
- **THEN** the palette lists the chat by its title and never the bookmark's text

### Requirement: Tasks are found by title
The palette SHALL find the open tasks of every task list (R4.9) by title, showing their list (the project's name, or the person's own list), and Enter SHALL open that list. It SHALL use the existing task calls and keep no copy of the lists.

#### Scenario: Find a project's task
- **WHEN** the project "Clientes 2027" has the open task "Send the invoice to Ana" and the person types "invoice" and presses Enter
- **THEN** the project's Tasks tab opens

### Requirement: New task from the palette
"New task" SHALL open the list of the project whose page or chat is on screen, else the person's own list, with the focus in its new-task field. With two or more characters typed (not a `#tag`), the last action SHALL add the typed text as a task to that same list, with a toast that offers Undo.

#### Scenario: Add a task from what was typed
- **WHEN** the person, in a chat of the project "Clientes 2027", types "buy bread", which matches nothing, and presses Enter
- **THEN** "buy bread" is added to that project's tasks and a toast says so with Undo, which removes it
