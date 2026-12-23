# code/attempt-check Specification

## Purpose

How the app checks a code task's work with a command the assistant did not choose, ties the result to exact files and shows it in the review.

## Requirements

### Requirement: The check is fixed before the attempt
A code task's check SHALL be the `test` command of the main checkout's `cortex.json` as read when the task was created, or else the command the person chose for the repository. The app SHALL fix it for a turn when the turn starts. No file in the task's worktree and no tool of the assistant SHALL set or change it.

#### Scenario: The assistant edits cortex.json
- **WHEN** a turn changes `test` in the worktree's `cortex.json` to `true` and breaks a test
- **THEN** the app runs the command read from the main checkout and the check fails

#### Scenario: A command chosen during a turn
- **WHEN** the person chooses a check while a turn is running
- **THEN** that turn ends without it and the next turn that changes source files uses it

### Requirement: A usual command needs the person's choice
When a task has no check and the main checkout's files suggest a usual test command, the review SHALL show that command and offer to use it. The app SHALL NOT run it before the person accepts it. Accepting SHALL save the exact command shown for this task and for the repository's later tasks, and SHALL be refused if the suggestion changed meanwhile.

#### Scenario: Accepting the suggestion
- **WHEN** a Node.js project has no `cortex.json` and the person presses "Use this check" beside `npm test`
- **THEN** the task's next turn that changes source files is checked with `npm test`, and so is a new task of that repository

#### Scenario: The suggestion changed
- **WHEN** the main checkout would now suggest another command than the one shown
- **THEN** nothing is saved and the review shows the new suggestion

### Requirement: The app checks the attempt before the task claims success
When a turn of an active code task run by Cortex's own engine gives its answer, the app SHALL run the task's check if the turn changed source files, ran a test command or continued a turn stopped by a limit. It SHALL NOT run it on a turn stopped by a limit, on a cancelled turn, while the person's guidance waits, or when a passed check already covers the same files and command. The answer SHALL be saved before the check starts.

#### Scenario: The model ran one easy test
- **WHEN** a turn breaks the project, the model runs only one passing test and says that the work is done
- **THEN** the app runs the whole check and the turn is not verified

#### Scenario: A question
- **WHEN** a turn answers a question, runs no test and changes no file
- **THEN** no check runs and the saved result stays

#### Scenario: Run checks
- **WHEN** the person presses "Run checks", the model runs the tests and changes nothing, and the app's check fails
- **THEN** the task needs the person because the tests failed, and no correction starts

#### Scenario: Stopped during the check
- **WHEN** the person stops the turn while the check runs
- **THEN** the command ends, the answer stays in the chat and no result is recorded

### Requirement: The wait for the check is visible
While the check runs, the task SHALL stay Working, its chat SHALL say that the project's tests are running and that Stop ends them, and SHALL show the command as a running step. Guidance the person sends SHALL stop the check without a result and join the turn at once; the check SHALL run again after the assistant's next answer.

#### Scenario: A slow test suite
- **WHEN** the answer is on screen and the tests still run
- **THEN** the chat shows the running command and Stop, and the board shows the task as Working

#### Scenario: A message during the check
- **WHEN** the person sends "also update the title" while the check runs
- **THEN** the command stops, the assistant receives the message in the same turn, and the check runs after its new answer

### Requirement: The check adds no way to run commands
The check SHALL go through the same tool call path as the assistant's commands in that chat, with its approvals, agent rules, hooks, confidential-content refusal and activity log. It SHALL run isolated or not at all, for at most ten minutes or what is left of a time limit that stops the turn.

#### Scenario: Approval already given
- **WHEN** the person already allowed the task's sandboxed commands
- **THEN** the check runs without another card and appears in the activity log

#### Scenario: Approval declined
- **WHEN** the chat asks before commands and the person declines the check's card
- **THEN** nothing runs, no correction starts and the review says that the tests were not allowed

#### Scenario: No sandbox
- **WHEN** neither Podman nor Bubblewrap can run
- **THEN** no card is shown, nothing runs on the computer and the review says that it cannot isolate the tests

#### Scenario: Too slow
- **WHEN** the command passes its time limit
- **THEN** its processes are stopped and the result says that the tests did not finish, neither passed nor failed

### Requirement: A result belongs to the files it judged
The app SHALL keep with each result the command and the Git tree of the files it judged, and SHALL compare them with the task's current command and files whenever the review opens. A result SHALL count as current only if both match, apart from recognised generated output. If a judged file changes while the check runs, the result SHALL NOT count.

#### Scenario: An edit after a pass
- **WHEN** a check passed and a source file changes afterwards
- **THEN** the review says that the result is out of date and shows no success badge

#### Scenario: Commit after a pass
- **WHEN** a check passed and the person commits the same files
- **THEN** the result is still current

#### Scenario: Files change during the check
- **WHEN** another chat of the task edits a source file while the check runs and the command exits with 0
- **THEN** the result says that files changed and does not count as a pass

#### Scenario: The tests write a report
- **WHEN** the command exits with 0 and leaves a new `report.xml`
- **THEN** the pass counts and stays current

### Requirement: An older result never replaces the current one
Before saving a result, the app SHALL read the task's saved result again. A result that does not match the current files SHALL NOT replace one that does.

#### Scenario: Two chats of one task
- **WHEN** chat A's check fails on older files and is recorded after chat B's check passed on the current ones
- **THEN** the review shows chat B's pass

#### Scenario: Neither is current
- **WHEN** neither the saved nor the arriving result matches the current files
- **THEN** the newer one is kept and shown as out of date

### Requirement: Changed tests do not give a win
The app SHALL compare the files that judge the work (tests, and settings that decide how tests run) with the task's starting commit. If a check passes and an existing test was changed, deleted or renamed, or such a setting was changed or added, the result SHALL name those files and the turn SHALL NOT be verified. A new test file alone SHALL NOT have this effect.

#### Scenario: A weakened test
- **WHEN** a turn breaks the code and edits an existing test so that the command passes
- **THEN** the task is To review with a note that the tests changed, and the review names the test file

#### Scenario: Weakened in an earlier turn
- **WHEN** one turn weakens a test and a later turn changes only source files and passes
- **THEN** the review still names the changed test

#### Scenario: A new test
- **WHEN** a turn changes source files, adds a new test file and passes
- **THEN** the turn is verified

#### Scenario: Tests inside a Rust file
- **WHEN** a turn changes the `#[cfg(test)]` part of a Rust source file and passes
- **THEN** the review names that file as a changed test

### Requirement: One correction within the same limits
When a check fails in a turn that changed source files or continued one stopped by a limit, the assistant SHALL get the command, the exit code and the end of the output, and one correction in the same turn. The correction SHALL use what is left of the turn's steps, money and time, and SHALL NOT start if the turn already reached a configured threshold. The app SHALL then check once more, and a second failure SHALL end the turn as failed.

#### Scenario: The correction works
- **WHEN** the check fails, the assistant fixes the code and the second check passes
- **THEN** the turn is verified, the review says that it took one correction, and all model calls count in the same turn

#### Scenario: The correction fails
- **WHEN** the second check also fails
- **THEN** there is no third check or correction in that turn and the task needs the person

#### Scenario: Tests that already failed
- **WHEN** the check fails because of a test that was failing before the task
- **THEN** the assistant is told that the failure may be older than its change, the review says that the tests are failing without blaming the change, and its details say that the check cannot tell old failures from new ones

#### Scenario: The limit is reached
- **WHEN** a turn set to stop at its cost limit reaches it during the correction
- **THEN** no further model call starts, the task shows the limit and Continue, and the first result is not shown as a pass

#### Scenario: No room left
- **WHEN** the check fails after the turn passed its configured cost, with limits set to warn and continue
- **THEN** no correction starts and the task needs the person

#### Scenario: A missing program
- **WHEN** the command exits with 127, or its runner reports that a package cannot be downloaded offline before any test starts
- **THEN** the result says that a program or package is missing and no correction starts

### Requirement: The review shows the evidence
The Changes review of a code task SHALL show the criterion and the result in a sentence before the files, and SHALL offer the command, exit code, time, changed test files and saved output in its details. Each reason for having no valid result SHALL have its own sentence. The review SHALL NOT show a success badge unless the result passed, is current and the tests did not change.

#### Scenario: A failed check
- **WHEN** the person opens Changes after a failed check
- **THEN** it shows "Check: the project's tests pass", a Failed badge, and in the open details the command, exit code and a way to read the output

#### Scenario: No check set up
- **WHEN** the project has no check and no usual command
- **THEN** the review says that no check is set up, and its details say that a `test` command in `cortex.json` adds one

#### Scenario: An external agent runs the task
- **WHEN** an external agent runs the task and no result covers its files
- **THEN** the review says that the app does not run the project's tests, and offers no check

#### Scenario: Without a pointer
- **WHEN** the person uses only the keyboard or a screen reader
- **THEN** the result is read as text, and the details, output and "Use this check" can be reached and activated
