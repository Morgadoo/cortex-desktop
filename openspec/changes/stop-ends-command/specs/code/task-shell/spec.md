## ADDED Requirements

### Requirement: Stop ends the command and everything it started
Stop, a time limit, quitting the app and a crash of the app SHALL end an isolated command with every process it started, whether that process runs or waits, at any moment from its start. This SHALL hold for the shell tool, background commands, `run_code` and animations under bubblewrap, and for the container of a single command. The app SHALL stop only processes that it started, and SHALL check that a number still belongs to the same process before it uses it.

#### Scenario: Stopped right after it starts
- **WHEN** the person stops a turn while its command's sandbox is still being made
- **THEN** the command does not start, and no process of the sandbox is left

#### Scenario: Stopped while it runs
- **WHEN** a command has started processes in the background, also ones in a session of their own, and reaches its time limit
- **THEN** none of them is left when the result is returned

#### Scenario: The app ends without a chance to act
- **WHEN** the app crashes while commands run or are starting, in bubblewrap or in a container
- **THEN** those commands end by themselves within moments, and their containers are removed

#### Scenario: A background command
- **WHEN** the person stops a background command in the Terminal panel
- **THEN** it is shown as stopped once its last process is gone

#### Scenario: The last lines
- **WHEN** a background command ends
- **THEN** it is shown as ended once its last output is there, or a second later when a job it left keeps the output open

#### Scenario: Other programs
- **WHEN** a command is stopped
- **THEN** no process outside that command ends

### Requirement: An isolated command starts only when the app can stop it
The app SHALL hold a command in bubblewrap until it knows the sandbox's first process and has told it to what ends the command after a crash. When it cannot, the command SHALL NOT start.

#### Scenario: A slow start
- **WHEN** the computer is busy and the app learns the process late
- **THEN** the command starts late, with its own arguments, output and exit code
