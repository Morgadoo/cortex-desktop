# Spec Delta

## ADDED Requirements

### Requirement: An app keeps its own data
A mini app's `localStorage` SHALL work and SHALL keep what it stored between openings, the same in the chat, the panel, the expanded view, the gallery and the app's own window, and across the app's versions. `sessionStorage` SHALL work for one opening. The frame's `sandbox` attribute and the app's content security policy SHALL NOT change for it.

#### Scenario: Open again
- **WHEN** an app stores a value, Cortex is closed and the app is opened again
- **THEN** the app reads the value

#### Scenario: Closing the app's window
- **WHEN** the person closes an app's own window right after the app stored a value
- **THEN** the window leaves the screen at once, the value is written, and a copy opened next reads it

#### Scenario: An app that does not answer
- **WHEN** the person closes an app's own window and its page or app does not say that everything is written
- **THEN** the window is destroyed all the same within two seconds

#### Scenario: An older version
- **WHEN** the person goes back to an older version of an app that saved data
- **THEN** the data is still there

### Requirement: An app reaches only its own data
The host SHALL decide whose data a request is from the frame or window it made, never from the message. MCP interfaces SHALL have no stored data.

#### Scenario: Another app
- **WHEN** two apps use the same key
- **THEN** neither reads the other's value

#### Scenario: An interface asks
- **WHEN** an MCP interface sends a storage message
- **THEN** nothing is stored

### Requirement: Stored data is bounded
An app SHALL keep at most 5 million characters and all apps together at most 100 MB. A write beyond a limit SHALL throw an error the app can catch.

#### Scenario: Too much
- **WHEN** an app stores more than its limit
- **THEN** `setItem` throws `QuotaExceededError` and what it stored before is unchanged

### Requirement: Stored data stays with the app on this computer
The data SHALL be sealed at rest as the app's versions are, SHALL be removed with the app and SHALL be part of "Export all data". Sync SHALL NOT send it. The data of an app made in a temporary chat SHALL be kept in memory only.

#### Scenario: Deleting the app
- **WHEN** the person deletes an app that saved data
- **THEN** the data is gone

#### Scenario: A temporary chat
- **WHEN** an app of a temporary chat stores a value
- **THEN** nothing of it is written to disk

### Requirement: The person sees and clears stored data
The app's "More actions" menu SHALL say how much an app saved and SHALL clear it after a confirmation.

#### Scenario: Clearing
- **WHEN** the person clears an app's saved data
- **THEN** the app opens as new, and its versions stay

### Requirement: An older copy does not overwrite a newer save
When an app is open more than once, a copy that has not seen the latest save SHALL NOT write, and the person SHALL be told beside that copy, with a way to reload it.

#### Scenario: Two copies
- **WHEN** one copy saves and then another, loaded before, saves
- **THEN** the second save is refused and that copy says it is not being saved

### Requirement: An older version does not write over the app's data
An older version of an app SHALL read the app's saved data and SHALL NOT change it.

#### Scenario: Running an older version
- **WHEN** an older version stores something
- **THEN** the saved data stays as it was and the person is told that this version is not saving
