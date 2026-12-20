## ADDED Requirements

### Requirement: A command gets the time it needs and keeps its output
The shell tool SHALL stop a command after 120 seconds unless the call's `timeout` gives it longer, up to 30 minutes, and its description SHALL state both. A command stopped at its limit SHALL return an error that says how to give it longer and carries the end of what it had printed on each stream (3,000 characters at most). Its whole process tree SHALL be stopped, as before.

#### Scenario: A test suite that takes three minutes
- **WHEN** the model runs it with `timeout` 300000
- **THEN** the command runs to its end and its output is returned

#### Scenario: A command stopped at its limit
- **WHEN** a command prints progress and is stopped at its limit
- **THEN** the error says it timed out, names the `timeout` argument, and shows the end of the progress it printed

### Requirement: A job left in the background does not hold the call
When a command's shell ends while a process it started still holds the command's output, the call SHALL return within about half a second with the output read so far, that process SHALL be stopped, and the result SHALL say so and how to leave a process running (its output sent to a file). A process that does not hold the command's output SHALL be left alone.

#### Scenario: A server started with an ampersand
- **WHEN** the model runs `server & echo started`
- **THEN** the call returns "started" at once, the server is stopped, and the result says how to leave one running

### Requirement: Writing a new file creates its folders
`fs_write` to a file whose folders do not exist yet SHALL create them, when the path, resolved from its deepest existing folder with links followed, lies inside a folder the session may write to. Otherwise nothing SHALL be created. A path through a link that points nowhere SHALL be refused.

#### Scenario: A file in a new package folder
- **WHEN** the model writes `src/pkg/deep/mod.py` and `src/pkg` does not exist
- **THEN** the folders and the file are created in one call

#### Scenario: A link that leaves the allowed folder
- **WHEN** the path goes through a link inside the allowed folder that points outside it
- **THEN** the write is refused and nothing is created outside

### Requirement: A coding session is told how the project's tests usually run
When the repository's `cortex.json` names no test command, the coding session's prompt SHALL name the usual one for the kind of project the files at the folder's root show (Go, Rust, Node, Python, Maven, Gradle). Where they show none, the prompt SHALL say nothing about tests.

#### Scenario: A Go module
- **WHEN** a coding session starts in a folder with a `go.mod` and no `cortex.json`
- **THEN** its prompt says the tests run with `go test ./...`

#### Scenario: The other kinds
- **WHEN** the folder has a `Cargo.toml`, a `pyproject.toml` (or `pytest.ini`, `tox.ini`, `setup.cfg`, `setup.py`), a `pom.xml` or a `gradlew`
- **THEN** the prompt names `cargo test`, `python -m pytest`, `mvn test` or `./gradlew test`

#### Scenario: A Node package
- **WHEN** the folder's `package.json` has a `test` script and a `pnpm-lock.yaml`
- **THEN** the prompt names `pnpm test` (`yarn test` with a `yarn.lock`, `npm test` otherwise)

#### Scenario: A package with no test script
- **WHEN** the folder's `package.json` has no `test` script
- **THEN** the prompt names no test command

### Requirement: One edit call can make several changes to a file
The file edit tool SHALL accept `edits`, a list of replacements applied in order, each on the text the one before left. If one of them does not match, or matches more than once without `replace_all`, the file SHALL be left as it was and the error SHALL say which edit it was and that none was applied. A call with a single `old_string` and `new_string` SHALL work as before. The coding rules SHALL ask for all the changes to one file in one call, and for a file to be read whole once.

#### Scenario: Three changes to one file
- **WHEN** the model sends three replacements for one file and all match
- **THEN** the file holds the three changes and the result shows the lines around each

#### Scenario: The second of three does not match
- **WHEN** the second replacement's text is not in the file
- **THEN** the file is unchanged and the error names edit 2 of 3
