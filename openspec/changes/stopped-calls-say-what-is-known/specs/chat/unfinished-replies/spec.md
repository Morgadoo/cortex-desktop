## ADDED Requirements

### Requirement: A call without a result says what is known
When a reply is stopped, a tool call that had finished SHALL keep its result. For every other call the model and the person SHALL be told what is known: that nothing was done, when it had not started or its approval card was waiting; that it may have done part or all of its work, when it was running. A call that the app knows to only read SHALL carry no such warning, and one it does not know SHALL count as acting. The app SHALL NOT run any of them again by itself.

#### Scenario: One finished, one running
- **WHEN** the person stops a reply after one of its calls finished and while another runs
- **THEN** the first keeps its result, and the model is told to check what the second one did before doing it again

#### Scenario: A card was waiting
- **WHEN** the person stops a reply while an approval card waits
- **THEN** that call, and those after it, are said not to have started, and nothing was done

#### Scenario: A call that reads
- **WHEN** the person stops a reply while a call that only reads is running
- **THEN** it is said to have changed nothing

### Requirement: A result lost by closing is said
When Cortex closed before a call's result was kept, the next request SHALL say so to the model right after that call, and the chat SHALL show it, never as done and never as still running. This SHALL hold for chats saved earlier, without changing them.

#### Scenario: Closed while a command ran
- **WHEN** Cortex ends while a command runs and the chat is opened again
- **THEN** the chat says that the result was not kept and that the command may have done part of its work, and nothing runs until the person asks

#### Scenario: Continue
- **WHEN** the person continues that reply
- **THEN** the model is told that the call may have done nothing, part or all of its work, and to check first
