## Purpose

What an approval card says of where a push goes, and what its yes covers.

## ADDED Requirements

### Requirement: The card of a push names its addresses
The approval card of a command that pushes SHALL name every address that Git would push to, after every rewriting and with the remote that the branch uses when the command names none. They SHALL be read by the code that the app's own pushes use. Reading them SHALL NOT start a program that the repository names, use the network or fetch objects.

#### Scenario: The settings send it elsewhere
- **WHEN** the assistant wants to run `git push origin main` and a `pushInsteadOf` rule changes that address
- **THEN** the card names the address after the rule

#### Scenario: Several addresses
- **WHEN** the remote has two addresses for pushing
- **THEN** the card names both

#### Scenario: No remote in the command
- **WHEN** it is `git push` and the branch pushes to the remote `fork`
- **THEN** the card names the address of `fork`

### Requirement: The card says when Cortex cannot tell
Where the address is not certain, the card SHALL say that Cortex cannot tell where the command sends the work, and SHALL NOT name an address. This SHALL hold for a line that is not only plain words, another folder, an address in place of a remote, a program that may push by itself and an isolated command. Whether a card comes SHALL NOT change.

#### Scenario: Another folder
- **WHEN** the command is `cd ../other && git push` or `git -C ../other push`
- **THEN** the card says that Cortex cannot tell, and names no address

#### Scenario: A commit before the push
- **WHEN** the command is `git add -A && git commit -m "x" && git push`, in plain words
- **THEN** the card names the address as for `git push` alone

#### Scenario: One of two
- **WHEN** a line has two pushes, one to a known remote and one to an address
- **THEN** the card says only that Cortex cannot tell

### Requirement: No credentials in what is said of a push
An address SHALL be without user name, password and token on the card, on the phone and in the activity log. The message on the phone for a confidential chat SHALL stay as it is for any other step.

#### Scenario: A token in the address
- **WHEN** the address is `https://me:token@example.com/x.git`
- **THEN** the card, the phone and the log have `https://example.com/x.git`

#### Scenario: A confidential chat
- **WHEN** a confidential chat wants to push
- **THEN** the message on the phone has neither the address nor a word about the push

### Requirement: The yes is for the addresses of the card
After the person's yes the app SHALL read the addresses again. When the card named addresses and they are others by then, or can no longer be told, the command SHALL NOT run, and the assistant SHALL be told why.

#### Scenario: Changed while the card waits
- **WHEN** the address of `origin` changes while the card waits and the person then allows it
- **THEN** nothing is pushed, and the next push asks with the present address
