# artifacts/templates Specification

## Purpose

Defines the starting templates (Relatório, Carta, Notas de reunião, Apresentação simples): where the person picks one, the language they are written in, and how an artifact made from a template is saved, with or without a chat or project.

## Requirements

### Requirement: Built-in templates start a document or a presentation
Cortex SHALL offer four built-in templates: Report, Letter and Meeting notes, which create a Documento, and Simple presentation, which creates an Apresentação of five slides in Marp Markdown. Choosing one SHALL create the artifact at once, authored by the person (`aiGenerated: none`), with no chat and no model call, titled with the template's name, and open it in the panel; a document SHALL open ready to edit.

#### Scenario: A report from the template
- **WHEN** the person chooses the gallery's "From a template" tile, then Report
- **THEN** a document artifact titled "Report" is created with the headings Summary, Background, Findings, Recommendations and Next steps, and opens in the panel in edit mode

#### Scenario: A deck from the template
- **WHEN** the person chooses the "From a template" tile, then Simple presentation
- **THEN** a presentation artifact is created whose Markdown starts with `marp: true` and has five slides

#### Scenario: No model is asked
- **WHEN** a template is chosen
- **THEN** no chat is created and no model is called

### Requirement: Templates are written in the interface language
A template's title and text SHALL be written in the interface language the person uses, from strings translated like the rest of the interface.

#### Scenario: Portuguese
- **WHEN** the interface is in European Portuguese and the person chooses Meeting notes
- **THEN** the new document is titled "Notas de reunião" and its headings are in Portuguese
