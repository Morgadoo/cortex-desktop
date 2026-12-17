# models/gpu-memory Specification

## Purpose

Defines how the app shares the graphics card's memory among the local models it loads (chat, embeddings, reranker, the Decisor, voice): one owner at a time, sharing only when models fit, never stopping an answer, and the processor as the fallback.

## Requirements

### Requirement: One owner of the graphics card at a time
Before a local model is loaded on the graphics card, the app SHALL unload the models already on it that the new model would not fit beside. Models SHALL share the card only when their estimated sizes fit in the card's free memory with a margin. When the card's free memory cannot be read, only one owner SHALL be on the card at a time.

#### Scenario: Two models that do not fit
- **WHEN** the chat model holds most of the card and a voice model that does not fit beside it is loaded
- **THEN** the chat model is unloaded first and the voice model is loaded on the card

#### Scenario: Two models that fit
- **WHEN** the chat model is on the card and a small embedding model fits in the free memory left
- **THEN** both stay on the card and nothing is unloaded

#### Scenario: No reading of the card
- **WHEN** the card's memory cannot be read and another model is already on it
- **THEN** the other model is unloaded before the new one loads on the card

### Requirement: Ranks and pinning
A model in use SHALL NOT be unloaded: a chat turn on a built-in model SHALL keep its model until the turn ends. A model SHALL be unloaded only for one of the same rank or higher (voice above chat, chat above the Decisor, embeddings and the reranker). A model that cannot go on the card for these reasons SHALL be loaded on the processor.

#### Scenario: No eviction during a turn
- **WHEN** a chat turn is answering on a built-in model on the card and the voice model asks for the card
- **THEN** the chat model stays loaded and the voice model is loaded on the processor

#### Scenario: Another built-in model while a chat answers
- **WHEN** a chat is answering with one built-in model and another chat asks for a different built-in model
- **THEN** the answer goes on, and the second chat is told that another chat is still answering with a different model

#### Scenario: A background model does not take the card from the chat model
- **WHEN** the chat model fills the card and the embedding model is loaded
- **THEN** the chat model stays and the embedding model is loaded on the processor

### Requirement: Loads are taken one at a time
Requests to load models SHALL be handled one at a time, from the decision to the end of the load, so two loads never count the same free memory.

#### Scenario: Two requests at once
- **WHEN** two components ask to load models at the same moment
- **THEN** the second load starts after the first has finished, and the card's memory is never exceeded

### Requirement: Out of card memory falls back to the processor
When a model fails to load on the card because the card ran out of memory, the app SHALL load it on the processor without retrying on the card, and SHALL tell the person once, in the conversation, that the answer runs on the processor because the card had no room.

#### Scenario: A load that runs out of card memory
- **WHEN** the built-in chat model's server reports that the card ran out of memory while starting
- **THEN** the server is started again on the processor, the answer arrives, and the conversation shows one notice saying so

#### Scenario: Switching profile
- **WHEN** Privado is on and the person switches from Rápido to Equilibrado
- **THEN** Rápido's model is unloaded before Equilibrado's is loaded, and the answer comes from Equilibrado's model on the card or, if it has no room, on the processor
