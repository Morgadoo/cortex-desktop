## ADDED Requirements

### Requirement: What depends on the message comes last in the instructions
Text of the instructions that is chosen for the message (related facts, knowledge pages, glossary terms, and skills when only some are listed) SHALL come after all the text that is not, so that two messages of one chat share the longest possible beginning.

#### Scenario: Two messages about different things
- **WHEN** two messages of a chat bring different related facts
- **THEN** the instructions of both are the same up to the first related fact
