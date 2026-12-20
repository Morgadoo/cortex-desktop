# quality/release-smoke Specification

## Purpose

Verify that the Windows and macOS installers open a working app without publishing a release.

## Requirements

### Requirement: The release smoke test builds and installs the real installers
A workflow SHALL build the Windows installers (NSIS and MSI) and the macOS DMG (Apple silicon and Intel) the way the release workflow does, with `llama-server` inside (`tauri.llama.conf.json`). It SHALL install them as a person would: the MSI and the NSIS installer silently, the DMG opened and the app copied out of it. It SHALL keep the installers' sizes, the screenshots and the app's logs as artifacts.

#### Scenario: A manual run
- **WHEN** someone runs "Release smoke" from the Actions tab
- **THEN** the installers are built for Windows, macOS on Apple silicon and macOS on Intel, installed on a fresh runner and checked, and the sizes, screenshots and logs are kept

#### Scenario: Repeating the checks
- **WHEN** a manual run names an earlier run's id
- **THEN** it installs that run's installers without building them again

### Requirement: The release smoke test publishes nothing
The workflow SHALL run only by hand or on a pull request labelled `smoke`, never on a tag or a push to master. It SHALL publish no release, tag or update manifest.

#### Scenario: A pull request without the label
- **WHEN** a pull request is opened or pushed without the `smoke` label
- **THEN** the workflow does not run

#### Scenario: A run that passes
- **WHEN** a run finishes
- **THEN** the repository has no new release, tag or `updater` file

### Requirement: The installed app shows the welcome and answers a chat
On each system, the installed app started on an empty profile SHALL show the first-run welcome by itself. With the test model set up as a service, a message sent from the message box SHALL get the test model's reply, and the test model SHALL have received that message.

#### Scenario: Nothing set up
- **WHEN** the installed app starts on an empty profile
- **THEN** the welcome "Welcome to Cortex" opens, and a screenshot is kept

#### Scenario: A chat with the test model
- **WHEN** the person sends a message with the test model set up
- **THEN** its reply shows in the chat, and the test model's log has the message

### Requirement: Privado runs offline on the package's own llama-server
With Privado on, a built-in model in place and the network blocked for the app and the processes it starts, the installed app SHALL start the `llama-server` in its package's resource folder, SHALL say so in its log, and SHALL answer a message with it. No request SHALL reach a service, even one that is set up and reachable on this computer. The network block SHALL be checked to refuse another computer and allow this one before the app runs.

#### Scenario: Offline on Windows
- **WHEN** a firewall rule blocks the installed app and its `llama-server` from other computers and the person sends a message in Privado
- **THEN** the log names `llama.cpp\llama-server.exe` next to the installed executable, and a local answer shows

#### Scenario: Offline on macOS
- **WHEN** the installed app runs under a sandbox profile that allows only this computer's addresses and the person sends a message in Privado
- **THEN** the log names `Cortex.app/Contents/Resources/llama.cpp/llama-server`, and a local answer shows

#### Scenario: A service set up but not used
- **WHEN** the test service is set up and reachable while Privado answers
- **THEN** the test service receives no request
