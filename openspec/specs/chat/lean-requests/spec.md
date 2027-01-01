# chat/lean-requests Specification

## Purpose

Reduce model request size by deferring tool descriptions until needed while supporting providers that require the full list.

## Requirements

### Requirement: A request sends the core tools and loads the rest on demand
A chat's request SHALL send the core tools every time and SHALL hold back the built-in tools a chat uses now and then, such as the canvas and the usage statistics. The prompt SHALL name the waiting tools, `find_tools` SHALL load them for the rest of the chat, and a call to a waiting tool by name SHALL still run. An agent's run and a worker whose tools are chosen SHALL send their tools as before.

#### Scenario: A plain greeting
- **WHEN** the person sends "Olá" in a new chat
- **THEN** the request carries the core tools and `find_tools`, not the canvas or the usage statistics, and its tool definitions are less than half their size with every tool

#### Scenario: A message that needs a waiting tool
- **WHEN** the person asks how much they used this week
- **THEN** the model loads `usage_stats` with `find_tools`, the next step sends it, and the call runs

#### Scenario: A reminder
- **WHEN** the person writes "Remind me today at 17:00 to call Ana"
- **THEN** the first request already carries `add_todo`

### Requirement: A search for tools says when nothing fits
`find_tools` SHALL load the tools the request names first and then those that share enough of its other words, small words such as "an" not counted. A name SHALL NOT hide the rest of a request: when no tool fits its other words, the answer SHALL also show the other tools that can be loaded. When no tool is named or fits, and no ranking by meaning is set up, it SHALL load nothing, say so, and show every tool that can be loaded, so that the model can name one whatever the language of the request.

#### Scenario: Nothing does what was asked
- **WHEN** no email account is connected and the model asks for "send an email"
- **THEN** no tool is loaded, and the answer says that nothing fits and shows the tools there are

#### Scenario: A name among other words
- **WHEN** the model asks for "canvas, create an issue" and a tracker is connected
- **THEN** `canvas` is loaded first, and the tracker's tool after it

#### Scenario: A request in another language
- **WHEN** the model asks for "quanto gastei esta semana"
- **THEN** the answer shows `usage_stats` with what it does, and asking for `usage_stats` loads it

### Requirement: Every tool can be sent with each request
An advanced setting, "Send every tool with each request", off by default, SHALL send every built-in tool with every request, as before this change. Connectors past 30 tools SHALL still load on demand.

#### Scenario: The setting on
- **WHEN** the person turns on "Enviar todas as ferramentas em cada pedido" and sends "Olá"
- **THEN** the request carries every built-in tool and no `find_tools`
