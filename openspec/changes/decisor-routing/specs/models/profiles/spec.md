## MODIFIED Requirements

### Requirement: The picker shows profiles, and the full list only in advanced mode
The model picker SHALL show Automático, the three profiles with the model each one uses and the Privado switch, and SHALL show "Ver todos os modelos" with the full list, and "Comparar modelos…", only when "Mostrar opções avançadas" is on.

#### Scenario: Simple mode
- **WHEN** advanced options are off and the user opens the model picker
- **THEN** it shows Automático, Rápido, Equilibrado, Inteligente and the Privado switch, and no list of models

#### Scenario: Advanced mode
- **WHEN** advanced options are on and the user chooses "Ver todos os modelos"
- **THEN** the full list with search opens, and a model picked there is used for the next turns

#### Scenario: Comparing models
- **WHEN** the user opens the model picker on a new chat with more than one model
- **THEN** "Comparar modelos…" is offered only if advanced options are on

#### Scenario: Choosing Automático
- **WHEN** the person picks Automático in the model picker
- **THEN** the next messages are routed by the Decisor to one of the three profiles
