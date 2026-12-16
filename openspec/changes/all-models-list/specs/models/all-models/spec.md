# Spec Delta: models/all-models

## Purpose

Defines what "Ver todos os modelos" lists and how: one row per model and provider, dated versions folded under their base model, readable names, the model in use first, and search.

## ADDED Requirements

### Requirement: One row per model and provider
The full model list SHALL show a model that is listed more than once through the same provider only once, and SHALL keep the same model id offered by two providers as two rows, one under each provider.

#### Scenario: A model listed twice
- **WHEN** the model listing holds `openai/gpt-4.1` twice
- **THEN** the full list shows one row for it

#### Scenario: The same id through two providers
- **WHEN** `claude-sonnet-5-5` is offered by Anthropic and by an OpenAI-compatible gateway
- **THEN** the full list shows it once under each provider

### Requirement: Dated versions are folded under their base model
Model ids of the same provider that differ only by a date suffix (`-YYYY-MM-DD`, `-YYYYMMDD`, `-YYMM`) or a `-latest` alias SHALL form one row that shows the newest version (the undated id, else the `-latest` alias, else the newest date), with the other versions behind an expander under it, each of which can still be chosen.

#### Scenario: OpenAI snapshots
- **WHEN** the provider lists `gpt-4o`, `gpt-4o-2024-08-06` and `gpt-4o-2024-11-20`
- **THEN** the list shows one row "GPT-4o" for `gpt-4o`, and its expander holds `gpt-4o-2024-11-20` then `gpt-4o-2024-08-06`

#### Scenario: Compact dates and aliases
- **WHEN** the provider lists `claude-haiku-4-5-20251001` and `claude-haiku-4-5`, or `mistral-large-2512` and `mistral-large-latest`
- **THEN** each pair is one row showing `claude-haiku-4-5`, or `mistral-large-latest`, with the other in its expander

#### Scenario: Version numbers are not dates
- **WHEN** the provider lists `claude-sonnet-4-5` and `claude-sonnet-5-5`, or `mistral-large-4` and `mistral-large-4-0-8`
- **THEN** each is its own row

### Requirement: Readable model names
Each row SHALL show a readable name: the catalogue's display name without a "(latest)" or date suffix, or, for an id the catalogue does not know, a name built from the id; the exact id SHALL stay visible on hover and in the versions, and search SHALL match it.

#### Scenario: A gateway's ids
- **WHEN** a gateway lists `claude-sonnet-5-5` and `gpt-5-mini`, which the catalogue does not know
- **THEN** the rows read "Claude Sonnet 5.5" and "GPT-5 mini"

#### Scenario: A catalogue alias
- **WHEN** the catalogue names `claude-haiku-4-5` "Claude Haiku 4.5 (latest)"
- **THEN** its row reads "Claude Haiku 4.5"

### Requirement: The model in use comes first
The full list SHALL show the group of the model in use first and that model's row first in its group; when the model in use is an older version, its row's versions SHALL be shown open.

#### Scenario: A pinned model far down the list
- **WHEN** the model in use is `mistral/mistral-small-latest` and OpenAI and Anthropic are listed before Mistral
- **THEN** the Mistral group comes first and its first row is Mistral Small, marked as in use

#### Scenario: An older version in use
- **WHEN** the model in use is `openai/gpt-4o-2024-08-06`
- **THEN** the GPT-4o row is first and its versions are open with `gpt-4o-2024-08-06` marked as in use

### Requirement: Search finds every version
Search in the full list SHALL match a row by its readable name, by the id of any of its versions and by the provider name, and SHALL open the versions of a row that matches only through one of them.

#### Scenario: Searching for a snapshot
- **WHEN** the user types `2024-08` in the search box
- **THEN** the GPT-4o row is shown with its versions open
