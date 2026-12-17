# grounding/semantic-retrieval Specification

## Purpose

Defines semantic retrieval on this computer: the default embedding model and reranker, how they are served, the vector index's model and dimension, and what happens without a reranker.

## Requirements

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

### Requirement: Built-in GGUF embedding models run on a managed llama-server
A built-in embedding model packaged as GGUF SHALL be served by a managed `llama-server` started with `--embedding`, and reached through its OpenAI-compatible `/v1/embeddings` with the server's key.

#### Scenario: Embedding through the server
- **WHEN** semantic search embeds passages with the downloaded harrier
- **THEN** the passages are sent to the managed server's `/v1/embeddings` and its vectors are used

### Requirement: The vector index records its model and dimension
The app SHALL store the embedding model's id and the vectors' dimension with the vector index and with each cached set of vectors. When either changes, the app SHALL delete every stored vector and embed again; it SHALL NOT read, store or rank a vector whose width differs from the index's.

#### Scenario: The model changes
- **WHEN** the user switches from one embedding model to another and searches
- **THEN** the index records the new model and its dimension, and the old model's vectors are gone

#### Scenario: The width changes under the same name
- **WHEN** the server answering for a model name starts returning vectors of another width
- **THEN** the next search rebuilds the index at the new width and no cache on disk keeps the old one

#### Scenario: A ragged answer
- **WHEN** an embedding server returns vectors of different widths in one answer
- **THEN** the call fails and nothing is stored

### Requirement: Qwen3-Reranker-0.6B reranks search results when it is on this computer
The default reranker SHALL be the built-in `qwen3-reranker-0.6b`, served by a managed `llama-server` started with `--reranking` and called at `/v1/rerank` with the documents under `documents`. Library search SHALL rerank its BM25 and semantic candidates with it when it is downloaded. When no reranker is available, the ranking SHALL be the one without reranking, with no note; when a reranker was available and failed, the ranking SHALL be the one without reranking, with a note.

#### Scenario: Reranked
- **WHEN** the reranker is available and scores the third candidate highest
- **THEN** the third candidate comes first

#### Scenario: No reranker
- **WHEN** the built-in reranker is not downloaded
- **THEN** the results are in the fused order and no note is added

### Requirement: Built-in retrieval models are verified downloads that run on the processor
The catalog SHALL list `harrier-oss-v1-0.6b` (embedding) and `qwen3-reranker-0.6b` (reranker) with their GGUF file and pinned SHA-256, downloaded only when the user asks in Settings. Their servers SHALL run on the processor and use no GPU.

#### Scenario: Listed with their checksum
- **WHEN** the Built-in models card is shown
- **THEN** both models are offered, and each one's weights are pinned by SHA-256
