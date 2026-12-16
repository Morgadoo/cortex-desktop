## ADDED Requirements

### Requirement: Privado prefers the provisional default models
With "Privado (no computador)" on and no model chosen by the user for a profile, the profile SHALL use an installed model that matches its provisional default (Rápido Qwen3.5-4B, Equilibrado Qwen3.5-9B, Inteligente Gemma 4 26B-A4B, provisional until decision C4), and otherwise choose by size.

#### Scenario: The provisional default wins over size
- **WHEN** Privado is on and the computer has qwen3.5:2b, qwen3.5:4b, qwen3.5:9b, a 14B model and gemma4:26b
- **THEN** Rápido uses qwen3.5:4b, Equilibrado qwen3.5:9b and Inteligente gemma4:26b

#### Scenario: Without the default, size decides
- **WHEN** Privado is on and no installed model matches a profile's default
- **THEN** that profile is chosen by size as before

### Requirement: Gateway models reason where their maker's model does
A model served by a provider whose catalog does not list it, such as an OpenAI-compatible gateway, SHALL be described (reasoning, tools, context window, name) by the catalog entry of the same model id at the vendor that makes it, when one exists; a model found nowhere SHALL be treated as not reasoning, as before.

#### Scenario: Claude through a gateway
- **WHEN** the gateway is set up as the OpenAI provider with the model claude-sonnet-5-5
- **THEN** the model counts as reasoning, the thinking level is offered, and Inteligente asks it to reason

#### Scenario: An unknown gateway model
- **WHEN** the gateway serves a model id no vendor in the catalog lists
- **THEN** it counts as not reasoning and no reasoning is requested
