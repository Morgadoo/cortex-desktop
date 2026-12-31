## MODIFIED Requirements

### Requirement: Computer use goes through a screen
Computer use SHALL capture the screen, act on it and read the window in front through one `Screen` interface, whether the screen is the person's own or an agent's machine.

#### Scenario: Existing computer-use behaviour
- **WHEN** the existing computer-use tests run
- **THEN** they pass unchanged

## ADDED Requirements

### Requirement: A rule on apps needs to know the app
When the person has set a rule on which apps computer use may act in, of either kind, and the title of the window in front is not known, an action SHALL be refused, and the refusal SHALL say why and what the person can do. A screenshot SHALL NOT need a title.

#### Scenario: A rule and no title
- **WHEN** "Never act in these apps" or "Only act in these apps" has a rule, the title of the window in front is not known and the assistant asks to click
- **THEN** nothing is clicked, and the assistant is told that the title is not known and that the user can do the step or remove the rules

#### Scenario: No rules and no title
- **WHEN** both lists are empty and the title of the window in front is not known
- **THEN** the click runs under the approvals of the chat's mode

### Requirement: A rule does not hold where no window is open
Where it is certain that no window is open there is no app to protect, and an action SHALL go on whatever the rules. That SHALL be asked again before each action. Only an agent's machine can say it; on the person's own screen the action stays refused.

#### Scenario: An agent's machine with no window open
- **WHEN** a rule is set, the window manager of an agent's machine answers and lists no window, and the agent opens the desktop's menu and chooses the browser
- **THEN** both clicks run, and the next action is compared with the title of the browser's window

#### Scenario: Every window minimised, or a window manager that does not answer
- **WHEN** a rule is set and no window is in front, but it is not certain that none is open
- **THEN** the action is refused
