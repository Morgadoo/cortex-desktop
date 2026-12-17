## MODIFIED Requirements

### Requirement: harrier-oss-v1-0.6b is the default embedding model
With no embedding settings saved, the embedding model SHALL be the built-in `harrier-oss-v1-0.6b`, and semantic search SHALL stay off until the user turns it on. Search queries to a harrier model SHALL carry its retrieval instruction and passages SHALL NOT. OpenAI-compatible servers set by the user SHALL keep working. The candle model (MiniLM) SHALL be offered and work only in a build with `local-models`.

#### Scenario: A new install
- **WHEN** no embedding settings are saved
- **THEN** the settings name `builtin` and `harrier-oss-v1-0.6b`, semantic search is off, and no request is sent

#### Scenario: A Portuguese question found by meaning
- **WHEN** a library holds "Qualquer das partes pode denunciar este acordo com trinta dias de aviso prévio." and a passage about bread, and the user asks "Como cancelo a assinatura?"
- **THEN** the passage about ending the agreement comes first, though it shares no word with the question

#### Scenario: harrier is not downloaded
- **WHEN** semantic search is on with harrier and the model is not on this computer
- **THEN** the search answers with keyword matches and says semantic search could not run

#### Scenario: MiniLM in the default build
- **WHEN** the build has no `local-models`
- **THEN** Built-in models does not list MiniLM, the embedding card has no MiniLM preset, and a saved MiniLM setting gives keyword matches with a note
