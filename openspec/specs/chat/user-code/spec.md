# chat/user-code Specification

## Purpose

How people shape messages and answers with hooks and add their own tools as script tools, now that Functions are gone.

## Requirements

### Requirement: Hooks shape messages and answers

Hooks SHALL support the events `before_send` (the user's message before it is sent) and `after_answer` (a finished answer before it is kept). Such a hook SHALL get the event as JSON on its standard input. Exiting with 0, printing nothing SHALL keep the text, printed text (or `{"text": ...}`) SHALL replace it, and `{"block": "why"}` SHALL refuse it. Exit code 2 SHALL refuse it too. Several hooks SHALL run in order, each on the previous one's text.

#### Scenario: A hook takes personal data out of a message

- **WHEN** an enabled `before_send` hook prints the message with e-mail addresses replaced by `[email]` and the user sends "write to ana@example.com"
- **THEN** the model receives and the chat keeps "write to [email]"

#### Scenario: A hook refuses a message

- **WHEN** an enabled `before_send` hook exits with code 2 printing "No customer numbers here."
- **THEN** the message is not sent and the chat shows "Not sent." with that reason

#### Scenario: A hook rewrites an answer

- **WHEN** an enabled `after_answer` hook prints a new text for a finished answer
- **THEN** the conversation keeps the new text as the answer

### Requirement: The user chooses what a failing message hook does

A `before_send` or `after_answer` hook that fails (another exit code, it cannot start, or it runs past its time) SHALL be skipped by default, with the failure logged. A hook with the option "Stop" SHALL instead refuse the message, or withhold the answer, naming the hook. The option SHALL be in the Hooks card under Settings → Developer, in the advanced options.

#### Scenario: A broken hook does not stop the chat by default

- **WHEN** a `before_send` hook exits with code 1 and has the default option
- **THEN** the message is sent unchanged

#### Scenario: A broken privacy hook stops the message when asked to

- **WHEN** a `before_send` hook with the option "Stop" exits with code 1
- **THEN** the message is not sent and the reason names the hook

### Requirement: No Functions and no pipes

The app SHALL NOT offer Functions: no Functions card in settings, no `fn/` models in the model menu, and no commands to list, save, test or delete functions. A stored `chat/functions.json` SHALL be ignored.

#### Scenario: Settings without Functions

- **WHEN** the user opens Settings → Developer with advanced options shown
- **THEN** there are Hooks and Your tools cards and no Functions card

#### Scenario: Model menu without pipes

- **WHEN** a data folder holds a `chat/functions.json` with an enabled pipe and the user opens the model menu
- **THEN** no "Your functions" group and no `fn/` model are listed

### Requirement: The user's own tools are script tools

Tools the user writes by hand SHALL be script tools: JavaScript with `function main(args)` in the WebAssembly sandbox, with only the network hosts the user listed. Saving from the "Your tools" card SHALL test the tool with no access and, when the test runs, promote it, since the user saw the script. A tool whose test fails SHALL stay a candidate, not offered. Calls SHALL pass the approval gate as before.

#### Scenario: A hand-written tool is offered

- **WHEN** the user saves a tool `convert_units` whose `main` returns kilometres in miles and whose test runs
- **THEN** chats are offered `script__convert_units`, and calling it with `{"km": 10}` returns the miles

#### Scenario: A failing tool is not offered

- **WHEN** the user saves a tool whose test throws an error
- **THEN** the card shows the error and the tool is not offered to the model

### Requirement: The Your tools card manages every script tool

The card SHALL list the assistant's script tools and the user's, and SHALL let the user retire any of them. The app SHALL NOT offer `tool__` tools from `chat/tools/`.

#### Scenario: Retiring a tool

- **WHEN** the user retires a script tool from the card
- **THEN** it is no longer offered to the model

#### Scenario: Old custom tools are gone

- **WHEN** the data folder still holds `chat/tools/convert_units/tool.json`
- **THEN** no `tool__convert_units` is offered
