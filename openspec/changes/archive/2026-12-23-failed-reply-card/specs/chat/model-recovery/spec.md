## ADDED Requirements

### Requirement: A failed reply's card has one main action
The text of the card SHALL use the card's whole width. The actions SHALL stand in one row under the text, at one height, with one main action first: using another model when the card offers it, "Continue" otherwise. Copying the error for a report SHALL be under Details.

#### Scenario: An empty account
- **WHEN** a reply fails because the account is out of credit
- **THEN** "Use another model" is the main action, "Continue" stands beside it, and "Copy details" shows when Details is opened

#### Scenario: A narrow window
- **WHEN** the window is 720 px wide
- **THEN** the text still has the card's width and the actions wrap under it

### Requirement: A list of models opens at once
Opening the model menu or the list of another model SHALL show it at once with the models the window knows, without waiting for a server. Who answers on this computer SHALL be asked once per opening, sharing a request already under way, and the list SHALL change only when the answer differs. While nothing is known the list SHALL say that it is looking.

#### Scenario: Two slow servers on this computer
- **WHEN** two servers take almost two seconds each to answer and the person presses "Use another model"
- **THEN** the list is there at once, and the wait for both servers is that of one

#### Scenario: Choosing while it asks
- **WHEN** the person points at a model while the servers have not answered, and their answer is what was shown
- **THEN** nothing in the list moves
