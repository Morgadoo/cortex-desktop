# agents/live-runs Specification

## Purpose

Let the desktop app follow and control local runs started outside its window through a protected registry.

## Requirements

### Requirement: Every run is recorded in a registry on disk
Each run SHALL have its own folder `chat/live-runs/<id>/`, created when it starts, holding `run.json` (`formatVersion` 1) with its kind, origin, title, model, conversation, state, times, heartbeat and process. A window turn, a routine, a `-p` run and each turn of the terminal chat SHALL be recorded. Only the run's own process SHALL write its folder, and `run.json` SHALL be written whole.

#### Scenario: A headless run while it runs
- **WHEN** `cortex-desktop -p "question"` is running
- **THEN** its folder holds `run.json` with `state` "running", `origin` "terminal" and `kind` "headless", and `events.jsonl` holds the events streamed so far

### Requirement: Outside runs record their events
Runs started outside the window (`-p`, the terminal chat) SHALL also append `events.jsonl`, one line `{"v":1,"seq":n,"at":…,"event":…}` per event the window would draw, each line in one append. Workers' progress SHALL be recorded as their parent's `subagent` events.

#### Scenario: A worker's progress
- **WHEN** a recorded run hands a task to a worker
- **THEN** the worker's progress is in the run's `events.jsonl` as `subagent` events

#### Scenario: Recording turned off
- **WHEN** `cortex-desktop -p "question" --no-record` runs, or `CORTEX_NO_RECORD=1` is set
- **THEN** no folder is created under `chat/live-runs/`

#### Scenario: A finished headless run keeps only a summary
- **WHEN** a `-p` run finishes
- **THEN** its `events.jsonl` is deleted and `run.json` keeps its state, end time, model, cost and a title of at most 60 characters

### Requirement: The format is registered at version 1
The data folder's manifest SHALL know the format `liveRuns` at version 1, and `docs/data-formats.md` SHALL describe it.

#### Scenario: A new data folder
- **WHEN** the app writes the manifest of an empty data folder
- **THEN** `formats.liveRuns` is 1

### Requirement: The registry is sealed with encryption at rest
With encryption at rest on, `run.json` SHALL be sealed whole and each line of `events.jsonl` SHALL be sealed on its own with the data folder's key. With the data folder locked, a run SHALL record nothing, say so once on standard error, and run anyway.

#### Scenario: Round trip
- **WHEN** encryption is on and a run records events
- **THEN** no line of `events.jsonl` holds the event's text in the clear, and the app reads every event back

#### Scenario: Locked folder
- **WHEN** the data folder is encrypted and its key is not available
- **THEN** a `-p` run creates no registry folder and still answers

### Requirement: Heartbeat and interrupted runs
A running run SHALL renew `heartbeatAt` every 5 seconds. The app SHALL treat a run that says it is running as interrupted when its process is gone or has another start time (where the platform can tell), or when its heartbeat is older than 60 seconds; it SHALL then write the run's end for it, show it as "Interrupted", and never stop the process. The app SHALL delete the folders of runs that ended more than 24 hours ago, at start and every hour.

#### Scenario: A crashed run
- **WHEN** a `-p` process is killed while running
- **THEN** the app shows its run as "Interrupted" and its `run.json` says it failed

#### Scenario: A reused process id
- **WHEN** a run's `pid` belongs to a process started at another time than `pidStartedAt`
- **THEN** the run is interrupted

### Requirement: Starting the app keeps live runs' conversations
When the app starts, it SHALL delete temporary conversations except those of runs whose heartbeat is fresh and that have not ended.

#### Scenario: The app opens during a headless run
- **WHEN** the app starts while a `-p` run is answering in its temporary conversation
- **THEN** that conversation is kept and the run finishes with its answer

### Requirement: Outside runs are shown live in the app
The app SHALL read the registry every second while an outside run is live and every 5 seconds otherwise, and show runs started outside the window in the Activity list and in Hoje's Working section with an icon and a label for their origin, beside the window's own runs. A live run SHALL be in Working; an ended one SHALL be in Ended while the registry keeps it.

#### Scenario: A terminal run appears live
- **WHEN** the app is open and `cortex-desktop -p` starts in a terminal
- **THEN** within a few seconds a row "In the terminal" appears in Working, and opening it shows the reply as it streams

#### Scenario: It finishes
- **WHEN** that run ends
- **THEN** its row moves to Ended

### Requirement: An outside run opens read-only
Opening an outside run SHALL show what it streamed so far and what follows, read-only, drawn as the chat draws a reply.

#### Scenario: The app opens later
- **WHEN** the app opens while an outside run has already streamed part of its reply
- **THEN** opening the run shows the whole reply so far

### Requirement: Outside runs can be hidden
An advanced setting "Show runs started outside the app", on by default, SHALL hide outside runs from the window when off.

#### Scenario: Setting off
- **WHEN** "Show runs started outside the app" is off
- **THEN** no outside run is listed
