## ADDED Requirements

### Requirement: A run sees its programs and its own folder
Under bubblewrap, code run with `run_code` SHALL see the programs and system files it needs, read-only, and its own folder and the agent's home, writable. Nothing else of the computer SHALL be there. If this view cannot be made, the run SHALL NOT start with a wider one.

#### Scenario: Files of the run
- **WHEN** a run lists the folders of the computer
- **THEN** it finds the system's programs, the conversation's workspace and the agent's home, and no other folder with files

#### Scenario: Packages in an agent's environment
- **WHEN** an agent's run installs a package with pip or npm and a later run uses it
- **THEN** the package is found and its command runs

#### Scenario: Interpreter from a version manager
- **WHEN** Python or Node.js was installed with pyenv, nvm or uv in the home folder
- **THEN** a run starts it with its own libraries

#### Scenario: Names with the network on
- **WHEN** an agent that allows the network opens an HTTPS address in a run
- **THEN** the name is resolved and the certificate is checked

#### Scenario: The view cannot be made
- **WHEN** a folder that the run needs is not there
- **THEN** the run is refused with a message that names the folder
