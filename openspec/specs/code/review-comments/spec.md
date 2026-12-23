# code/review-comments Specification

## Purpose

Defines how the user comments on lines of a Code chat's diff in the Alterações panel and sends those comments to the agent as one message.

## Requirements

### Requirement: The user comments on a line or a range of the diff
In the Alterações panel, in the "Por confirmar" and "Ramo" modes and in the Unified and Split views, the user SHALL be able to pick a line of a file's diff, or a range of lines of one file, write a comment and add it. An added comment SHALL show inline under the last line it is about, with the file's line number or range.

#### Scenario: A comment on one added line
- **WHEN** the user clicks the line number of an added line 12 of `app.py`, types a comment and adds it
- **THEN** the comment shows under that line, labelled with line 12

#### Scenario: A comment on a range
- **WHEN** the user picks line 10 and then Shift-picks line 13 of the same file
- **THEN** lines 10 to 13 are selected and the added comment is labelled with lines 10–13

#### Scenario: A comment on a removed line
- **WHEN** the user comments on a line that the diff removes
- **THEN** the comment is labelled as a removed line, with its number in the old file

#### Scenario: The Split view
- **WHEN** the user switches to Split after adding a comment in Unified
- **THEN** the comment shows under the row that holds its line, and new comments can be added from either column

### Requirement: Pending comments are kept per conversation until sent
Comments SHALL belong to the conversation whose panel they were added in, SHALL survive closing and reopening the panel, switching mode or view, and restarting the app, and SHALL be removed only when the user removes them or sends them. The user SHALL be able to edit and remove each pending comment.

#### Scenario: Closing the panel
- **WHEN** the user adds two comments, closes Alterações and opens it again
- **THEN** both comments show under their lines and the send button counts two

#### Scenario: Another conversation
- **WHEN** the user opens Alterações in a different Code chat
- **THEN** none of the first chat's comments show

#### Scenario: Editing and removing
- **WHEN** the user edits a comment's text and removes another
- **THEN** the panel shows the new text, the removed comment is gone, and neither change is lost when the panel closes

#### Scenario: A comment whose line left the diff
- **WHEN** the diff changes so that a comment's line is no longer in it
- **THEN** the comment is still listed, under its file, and is still sent

### Requirement: Sending the comments makes one message for the agent
"Enviar comentários ao agente" SHALL send one chat message in the conversation that holds, for each comment in file and line order, the file path, the line or lines (new-file numbers, or old-file numbers for removed lines), the commented code as diff lines, and the comment's text, and SHALL then clear the conversation's comments. While the agent is answering, the message SHALL be queued behind the running reply instead.

#### Scenario: Two comments sent
- **WHEN** the user has a comment on line 12 of `app.py` and one on lines 3–4 of `util.py` and sends them
- **THEN** one user message appears in the chat quoting `app.py` line 12 and `util.py` lines 3–4, each with its code and comment, and the panel has no comments left

#### Scenario: Code that contains a fence
- **WHEN** a commented line contains three backticks
- **THEN** the quoted code block uses a longer fence, so the message stays well-formed Markdown

#### Scenario: The agent acts on the comment
- **WHEN** the comments are sent in a Code chat
- **THEN** the agent answers that message in the chat's folder and can change the commented lines

#### Scenario: The agent is still answering
- **WHEN** the user sends comments while a reply is running
- **THEN** the message joins the chat's queue and goes when the reply ends, and the comments are cleared

### Requirement: Commenting works from the keyboard
The diff's lines SHALL be reachable from the keyboard as one Tab stop per file, with the arrow keys moving between lines, Shift with an arrow extending the range, and Enter opening the comment form; the focused line SHALL show a visible focus indicator, and the diff, the comment field and every comment action SHALL have accessible names.

#### Scenario: Commenting without a mouse
- **WHEN** the user tabs into a file's diff, presses the down arrow twice, Shift+down once, then Enter, types and presses Ctrl+Enter
- **THEN** a comment on those two lines is added and focus returns to the diff

### Requirement: The review shows each changed file's content
The Alterações panel SHALL show a new, not yet tracked file's whole content as added lines, a deleted file's content as removed lines, and the path a renamed file came from. A new file's diff SHALL accept line comments and SHALL NOT offer "Reverter bloco". Each file's status SHALL be shown as a translated word.

#### Scenario: A new test file
- **WHEN** a task adds `test_calc.py` without committing it
- **THEN** the panel shows every line of `test_calc.py` as an addition, under the status "Novo ficheiro"

#### Scenario: A renamed file
- **WHEN** a task renames `calc.py` to `maths.py`
- **THEN** the panel shows "Renamed from calc.py." above that file's diff

### Requirement: The review sets apart files that tools made
Alterações SHALL separate new bytecode, tool caches and installed packages behind a count that opens their list. Only ordinary checkouts may use `CACHEDIR.TAG`. Task reviews SHALL show every committed path. "Confirmar tudo" SHALL omit generated files. Task commands SHALL set `PYTHONDONTWRITEBYTECODE=1` and keep pytest, mypy and Ruff caches outside the worktree in a task-specific folder.

#### Scenario: Python wrote bytecode
- **WHEN** a test run leaves `__pycache__/calc.cpython-315.pyc` in the worktree
- **THEN** the panel does not list it as a new file, and shows "1 ficheiro gerado ignorado", which opens on its path

#### Scenario: Committing everything
- **WHEN** the user presses "Confirmar tudo" with `calc.py` changed and `node_modules/` new
- **THEN** the commit holds `calc.py` and nothing under `node_modules/`

#### Scenario: Task tries to hide a source file
- **WHEN** a task leaves `* -diff` in `.gitattributes` and a cache tag beside a committed source file
- **THEN** the branch review shows the file, its changed lines and their counts

#### Scenario: Literal paths and review failures
- **WHEN** a path contains tabs, newlines or the text ` => `
- **THEN** the panel and PR draft use the literal Git path
- **AND** if Git cannot compute the review, the panel explains the failure and offers no commit or PR action

### Requirement: Readable review context
Review SHALL localise the project fallback, reveal the complete title, offer ID copying and explain line comments.

#### Scenario: Repeated file warnings
- **WHEN** several warnings concern one file
- **THEN** they are grouped and long commands remain readable without splitting words
