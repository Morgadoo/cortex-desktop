## ADDED Requirements

### Requirement: The context size comes from the person's own server
For a model on a server the person connected (Ollama, LM Studio or `llama-server`), the app SHALL ask that server for the context the model is loaded with and SHALL size the chat with it: when it is summarised, when old tool results are cut, and what the context view shows. The loaded size SHALL win over the model's maximum. A server that does not say SHALL keep the size the app knew before.

#### Scenario: A long chat on Ollama
- **WHEN** Ollama has the model loaded with 32,768 tokens and the chat passes 60 % of that
- **THEN** the earlier part is summarised before the next request, and the server does not refuse it

#### Scenario: Loaded smaller than the model can take
- **WHEN** the model can take 262,144 tokens and the server loaded it with 16,384
- **THEN** the chat is sized for 16,384

#### Scenario: A server that does not say
- **WHEN** the server has no such information, or takes longer than one second to answer
- **THEN** the message is sent as before, with the size from the catalogue

#### Scenario: Smaller than the instructions
- **WHEN** the loaded context is so small that the instructions and tools fill most of it
- **THEN** the chat is not summarised at every message

### Requirement: Only the configured address is asked, and seldom
The app SHALL ask only the address the person configured for that server, with the key saved for it, and SHALL NOT ask an OpenAI-compatible address outside this computer. It SHALL reuse the answer until a call to the model fails, a reply reports more than that size, the model goes unused for five minutes or the address changes.

#### Scenario: Two messages in a row
- **WHEN** the person sends two messages one after the other
- **THEN** the server is asked its size once

#### Scenario: Private
- **WHEN** Private is on and the server is another computer on the network
- **THEN** the server is not asked
