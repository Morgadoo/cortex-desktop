# settings/data-folder Specification

## Purpose

Protect saved data across upgrades by checking format versions, backing up files and recovering from failed migrations.

## Requirements

### Requirement: Every saved format has a version read at start
The data folder SHALL hold a plain manifest, `data-format.json`, that records a version for each format the app saves. At start, before anything else reads the folder, the app SHALL read it. An empty folder SHALL get a manifest with the current version of every format.

#### Scenario: First start in an empty folder
- **WHEN** the app starts and its data folder does not exist
- **THEN** the folder is created with `data-format.json` listing every format at its current version

#### Scenario: A format the folder never had
- **WHEN** the manifest lacks a format this version knows
- **THEN** that format is recorded at its current version and no migration step runs

#### Scenario: The trace database
- **WHEN** the trace database is opened for the first time
- **THEN** its `user_version` is 1

### Requirement: Migrations run in order, with a backup
When a format's recorded version is below the current one, the app SHALL apply that format's migration steps in order before the app reads the data. Before the first step it SHALL copy the files the steps touch, and the manifest, to a dated folder under `data-backups/`, and keep only the two newest such folders.

#### Scenario: A step from v0 to v1
- **WHEN** a format is at version 0 and a step from 0 to 1 exists
- **THEN** the step runs, the manifest records version 1, and a backup holding the files as they were exists

#### Scenario: Only two backups kept
- **WHEN** a third migration succeeds
- **THEN** only the two newest backup folders remain

### Requirement: A failed migration puts the data back
If a migration step fails, the app SHALL put back every touched file from the backup, restore the manifest, and tell the person that their data was put back and nothing was lost, without starting on the data.

#### Scenario: A step fails halfway
- **WHEN** a step changes a file and then fails
- **THEN** the file has its content from before, the manifest has its versions from before, and the person sees the dialog

### Requirement: Newer data is refused and never written
When the manifest records a format version above what the app knows, names a format it does not know, or cannot be read, the app SHALL show one message saying the data was saved by a newer version and was left untouched, and SHALL quit without writing to the folder.

#### Scenario: A version from the future
- **WHEN** the manifest records `conversations` at a version above the current one
- **THEN** the app shows the message and quits, and no file in the folder changed

### Requirement: A folder from before v1 is set aside, not deleted
A data folder that holds files but no manifest SHALL be treated as made before versão pessoal 1. A release build SHALL rename it to `<folder>-antes-da-v1-<date>` beside it, start with a new empty folder, and show one notice in plain words with a button that opens the old folder. A debug build SHALL NOT move it: it SHALL log what a release would do and how to choose, and move it only when `CORTEX_PRE_V1=move`, or mark it as v1 when `CORTEX_PRE_V1=adopt`.

#### Scenario: The beta's folder in a release build
- **WHEN** a release build starts on a folder written by the beta
- **THEN** that folder is renamed with every file intact, a new folder with a manifest is used, and the window shows the notice with "Open the old folder"

#### Scenario: The same folder in a debug build
- **WHEN** a debug build starts on that folder without `CORTEX_PRE_V1`
- **THEN** the folder stays where it is, unchanged and without a manifest, and the log says how to set it aside or adopt it

#### Scenario: Dismissing the notice
- **WHEN** the person chooses "Continue"
- **THEN** the notice does not show again and the old folder stays
