## Purpose

Say when a tool written in Cortex, by the assistant or by the person, counts as approved.

## ADDED Requirements

### Requirement: A written tool runs only when its approval can be checked
Cortex SHALL offer and run a written tool only when it can check that the tool is as the person approved it: with the signing key, or because Cortex itself saved it since it started. Otherwise the tool SHALL wait for approval.

#### Scenario: The keychain does not answer
- **WHEN** Cortex starts, the keychain does not give the signing key and there are approved tools
- **THEN** none of them is offered to the assistant, and calling one is refused with what to do

#### Scenario: Approved without a keychain
- **WHEN** the person approves a tool while there is no keychain
- **THEN** the tool works until Cortex closes, and waits for approval at the next start

#### Scenario: The key is back
- **WHEN** Cortex starts again and the keychain gives the key
- **THEN** the tools are approved as before, without a question

#### Scenario: Changed in the reply in which it was approved
- **WHEN** the assistant writes a tool again in the same reply in which the person approved it, and calls it
- **THEN** it does not run until the person approves it as it is now

### Requirement: A tool that waits is kept and can be approved again
A tool that waits for approval SHALL stay listed in "Your tools" with its script and what it may reach. The list SHALL say why it waits and what to do, and SHALL offer to approve it. Approving SHALL NOT extend access that was given until a date.

#### Scenario: Approving again
- **WHEN** the person approves a waiting tool from the list
- **THEN** its script and access are shown first, and after "Approve" the assistant can use it

#### Scenario: A new key
- **WHEN** the signing key was lost, a new one was made and the person approves a tool signed with the old one
- **THEN** the tool is approved as it is, without being written again
