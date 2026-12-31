## MODIFIED Requirements

### Requirement: Computer use goes through a screen
Computer use SHALL capture the screen, act on it and read the window in front through one `Screen` interface, whether the screen is the person's own or an agent's machine. When the person has set a rule on which apps it may act in, of either kind, and the title of the window in front is not known, an action SHALL be refused, and the refusal SHALL say why and what the person can do. A screenshot SHALL NOT need a title.

#### Scenario: Existing computer-use behaviour
- **WHEN** the existing computer-use tests run
- **THEN** they pass unchanged

#### Scenario: A rule and no title
- **WHEN** "Never act in these apps" or "Only act in these apps" has a rule, the title of the window in front is not known and the assistant asks to click
- **THEN** nothing is clicked, and the assistant is told that the title is not known and that the user can do the step or remove the rules

#### Scenario: No rules and no title
- **WHEN** both lists are empty and the title of the window in front is not known
- **THEN** the click runs under the approvals of the chat's mode
