## MODIFIED Requirements

### Requirement: Waiting calls and messenger texts say what is true
While a call waits for approval, its step SHALL say what it wants to do ("Quer executar um comando", "Quer editar um ficheiro"), or that it waits for approval, never that it was done. Each messenger's card SHALL say that chats started there follow its own "Permitir alterações" and "Enviar mensagens e agir em sites", and Telegram's that approvals by message are for steps waiting in the app.

#### Scenario: An edit waiting for approval
- **WHEN** a code task's edit of `calc.py` waits on its approval card
- **THEN** its step reads "Quer editar um ficheiro", and "Ficheiro editado" only after it ran

#### Scenario: What "Permitir alterações" says
- **WHEN** the person reads the help of "Permitir alterações" in a messenger's card
- **THEN** it speaks of writing and running, and not of sending, which has its own switch below it
