# Spec Delta: settings/interface-language

## Purpose

Defines how the interface's own text is written so that every language it is shown in can translate it: whole sentences with numbered slots, plural forms chosen by each language's rules, and the automatic check that keeps it so.

## ADDED Requirements

### Requirement: Interface text is whole sentences
Every sentence the interface shows SHALL come from one catalog entry, with `{0}`-style slots for inserted values. The interface SHALL NOT build a sentence by joining translated pieces, by ending a word with a condition, or by splitting a sentence across elements; a sentence with an element inside SHALL be placed from its whole translated template.

#### Scenario: A sentence with a folder button inside
- **WHEN** the interface is in Portuguese and a Code chat's home asks for a folder
- **THEN** the heading is the Portuguese translation of "Ready for a session in {0}?" with the folder button in the slot

#### Scenario: The greeting
- **WHEN** the interface is in Portuguese, it is morning and the user's name is set
- **THEN** the greeting is the Portuguese of "Good morning, {0}. Ready when you are" with the name in place

#### Scenario: A version label
- **WHEN** the interface is in Portuguese and an artifact shows version 2 of 3
- **THEN** the label reads "Versão 2 de 3"

### Requirement: Counts use each language's plural forms
Text with a count SHALL be written as a pair of English sentences (one, other), and each bundled language SHALL translate its plural sentence as one plural expression whose branch is chosen with that language's plural rules (`Intl.PluralRules`), with every form the language needs (Arabic: zero, one, two, few, many, other).

#### Scenario: One tool and several tools in Portuguese
- **WHEN** the interface is in Portuguese and an answer's activity line counts 1 command and 3 searches
- **THEN** it reads "1 comando · 3 pesquisas", each phrase translated whole

#### Scenario: French zero is singular
- **WHEN** the interface is in French and a count is 0
- **THEN** the French "one" form is shown

#### Scenario: Arabic forms
- **WHEN** the interface is in Arabic and a count is 0, 1, 2, 5, 11 or 100
- **THEN** the zero, one, two, few, many and other forms are shown respectively

#### Scenario: Days ago
- **WHEN** a recent file was used 1 day ago, or 4 days ago
- **THEN** it reads "Yesterday", or the language's form of "{0} days ago" for 4

### Requirement: The i18n check rejects sentences built from pieces
`npm run check:i18n` SHALL fail when interface text in the page's source is joined with `+`, ends a word with a conditional suffix, is picked by comparing a count with 1, inserts words picked by a condition into a sentence, or splits a sentence across call arguments, naming the file, line and rule. A line SHALL be exempt only with an `i18n-ok:` comment giving a reason.

#### Scenario: A concatenation is added
- **WHEN** a view adds `'Updated ' + time + ' ago'`
- **THEN** `npm run check:i18n` fails and names the file, the line and the rule `plus`

#### Scenario: A whole sentence passes
- **WHEN** a view writes `` `Updated ${time} ago` `` or `plural(n, { one: '{0} tool', other: '{0} tools' })`
- **THEN** the rule reports nothing for it

#### Scenario: An exemption needs a reason
- **WHEN** a flagged line carries `// i18n-ok:` with no reason
- **THEN** it is still reported; with a reason, it is not

### Requirement: The i18n check rejects incomplete plural translations
`npm run check:i18n` SHALL fail when a bundled language's translation of a plural pair is missing, is not a plural expression, or lacks a form the language needs, and when a plural expression in a translation file does not parse.

#### Scenario: A missing Arabic form
- **WHEN** the Arabic translation of a plural pair lacks the `few` branch
- **THEN** `npm run check:i18n` fails naming the pair and the language
