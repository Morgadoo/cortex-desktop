## MODIFIED Requirements

### Requirement: Pushing asks first, and a repository without a remote merges locally
The app SHALL ask before pushing a task's branch, naming the branch, the remote and every address that Git pushes to, without user names and passwords. When the task's repository has no remote, the app SHALL offer no PR and SHALL offer a local merge into the default branch instead.

#### Scenario: Pushing asks first
- **WHEN** the user sends the edited draft
- **THEN** the app asks to push the branch to the named remote, and nothing is pushed if the user declines

#### Scenario: Git pushes to other addresses than it reads from
- **WHEN** the settings give `origin` one address for reading and two for pushing
- **THEN** the question names the two for pushing

#### Scenario: No remote
- **WHEN** the task's repository has no remote
- **THEN** no PR is offered and the task offers a local merge into its default branch

## ADDED Requirements

### Requirement: A push goes only to the addresses the user agreed to
In its own pushes, the app SHALL read the addresses again right before sending, those of large files too. When they are not the ones the user agreed to, it SHALL NOT send the branch and SHALL ask again. This SHALL hold for a task's pushes, a chat's pull request and the deletion of a task's branch on the remote. A command of the assistant is not among them: it SHALL ask for approval with its text.

#### Scenario: The addresses change after the question
- **WHEN** the user agrees and the settings have another address by the time the branch would be sent
- **THEN** the branch is not sent and the question comes again with the present address, saying that large files may already have gone to the earlier one

#### Scenario: Large files go to another place
- **WHEN** the push holds Git LFS files and the settings send them to another path of the same server
- **THEN** the question names that address on a line of its own

#### Scenario: Large files go by SSH
- **WHEN** the settings send the large files to an SSH address other than the push's
- **THEN** the question names that SSH address, with its port when it is not 22 and without a user name

#### Scenario: Two rules lead to different places
- **WHEN** two rewriting rules for the same beginning give the large files different addresses
- **THEN** nothing is sent, and the message says that the address cannot be told

#### Scenario: White space at the end of an address
- **WHEN** an address begins or ends with white space
- **THEN** the question shows it in quotation marks

#### Scenario: A chat's pull request
- **WHEN** the user asks for a pull request while a background command runs
- **THEN** the question comes before the command is stopped and before a branch is made

#### Scenario: The addresses cannot be read
- **WHEN** Git cannot say where a push goes
- **THEN** nothing is sent and the user sees the error

#### Scenario: A clean-up deletes the branch on the remote
- **WHEN** the user cleans up a merged task whose branch is on the remote
- **THEN** the question names the addresses, and the branch is deleted at no other

#### Scenario: The addresses change during a clean-up
- **WHEN** the addresses change after the clean-up has begun to remove the task
- **THEN** the branch stays on the remote
