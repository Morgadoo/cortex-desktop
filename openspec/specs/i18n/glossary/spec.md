# i18n/glossary Specification

## Purpose

Keep product vocabulary consistent across the interface and catch conflicting terms during translation checks.

## Requirements

### Requirement: One name per concept, kept as data
The app SHALL keep, in `src-tauri/i18n/glossary.json`, one name per concept for each interface language (en, pt, es, fr, de, ar) and the words each language must not use for them, with exceptions listed by English string, each with a reason.

#### Scenario: The names
- **WHEN** a reader opens the glossary
- **THEN** it names chat, Code chat, code task, project task, routine, model profile, thinking level, machine and connection in each language

### Requirement: The string check fails on a forbidden word
`npm run check:i18n` SHALL fail when an English source string or a translation of a catalogued string uses a forbidden word, naming the language, the string, the word and the glossary's name for it, except for listed exceptions and settings' search keywords. An exception with no reason SHALL fail the check.

#### Scenario: A planted word
- **WHEN** the Portuguese translation of "Delete chat?" reads "Eliminar conversa?"
- **THEN** the check fails and names "conversa" and "chat"

#### Scenario: A sign-in phrase
- **WHEN** a Portuguese string says "Inicia sessão"
- **THEN** the check passes

### Requirement: A thinking level never takes a profile's name
The composer's thinking levels SHALL be named Direct answer, Think a little, Think and Think harder, and none SHALL equal a model profile's name.

#### Scenario: Portuguese
- **WHEN** the interface language is Portuguese
- **THEN** the levels read "Resposta direta", "Pensar um pouco", "Pensar" and "Pensar com mais afinco", and "Rápido" names only the profile
