## MODIFIED Requirements

### Requirement: Honest chat totals
The header and usage dialog SHALL show the same chat token total and only fully priced costs, apart from localized context details. The dialog SHALL first say how full the chat is and what it cost, and SHALL mark an estimate as one.

#### Scenario: Missing price
- **WHEN** a chat has unpriced usage
- **THEN** the dialog says that the price is not known, offers "Set price" beside it, and neither surface shows a monetary total

#### Scenario: An interrupted reply
- **WHEN** a reply broke off before its service said what it used
- **THEN** the cost has the mark "≈" and a sentence says why it is an estimate

## ADDED Requirements

### Requirement: How full a chat is
The usage dialog SHALL show the share of the model's window that the last request used, with a mark at the earliest point at which the engine itself sums up the older part of this chat, and SHALL say in words what happens there. It SHALL show no mark where the engine would sum up nothing.

#### Scenario: Older messages to summarize
- **WHEN** a chat is past the mark
- **THEN** the dialog says that Cortex sums up its older part before it answers the next message, and offers a new chat

#### Scenario: A model with a large window
- **WHEN** the model can read 1,000,000 tokens and the chat has steps to fold
- **THEN** the mark is at 19%, where the engine folds, and not at 60%

#### Scenario: One long exchange
- **WHEN** a chat is past 60% and has nothing older to sum up
- **THEN** there is no mark, and the dialog says that the next message does not make Cortex sum up its older part

#### Scenario: A model nobody sizes
- **WHEN** neither the catalogue nor the person's server says how much the model can read
- **THEN** the dialog shows the tokens without a percentage, and says which size Cortex assumes

### Requirement: What the next message carries
The usage dialog SHALL show what the next message carries in at most six groups named in everyday words, each with its tokens and its share, and the groups SHALL add up to what was measured. A group SHALL open to its exact parts, and no part the engine reports SHALL be left out, one the interface does not know included.

#### Scenario: A part added later
- **WHEN** the engine reports a part with a name the interface does not know
- **THEN** it is counted and listed under what Cortex needs to work

#### Scenario: A low or narrow window
- **WHEN** the dialog is taller than the window, or 360 px wide
- **THEN** its content scrolls, the title and Close stay in view, and both bars keep their height

### Requirement: The usage dialog always answers
The usage dialog SHALL open at once, and SHALL have words of its own for a chat with nothing sent, an external agent and numbers that cannot be read.

#### Scenario: Numbers that cannot be read
- **WHEN** the chat's file cannot be read
- **THEN** the dialog says so in plain words, with the cause under Details, and "Retry" reads it again in the same dialog
