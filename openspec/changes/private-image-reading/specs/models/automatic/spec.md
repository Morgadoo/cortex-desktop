## ADDED Requirements

### Requirement: An image read outside a turn follows the same privacy rules
With Privado on, or when an image sent to a model outside a turn (library OCR, a recording turned into a skill) is `confidential` or `restricted`, the image SHALL go only to a model on this computer that reads images; with none, the app SHALL send nothing and SHALL say what to do in one sentence. Otherwise the asked model SHALL read it as before.

#### Scenario: Privado with no model here that reads images
- **WHEN** Privado is on, the default model is a cloud model, no model on this computer reads images, and the person adds an image to a library
- **THEN** nothing is sent to any model and the app says that Privado keeps images on this computer and to download the Equilibrado model in Definições → Modelo or turn off Privado

#### Scenario: Privado with a model here
- **WHEN** Privado is on, the default model is a cloud model, a local server runs on this computer, and the person turns a recording into a skill
- **THEN** the screenshots go to the local server's model only

#### Scenario: A confidential image
- **WHEN** new artifacts are confidential, Privado is off and the default model is a cloud model
- **THEN** an image added to a library is read only by a model on this computer, or not at all with a sentence that says why

#### Scenario: A public image with the cloud allowed
- **WHEN** Privado is off and new artifacts are internal or public
- **THEN** the default model reads the image, as before

### Requirement: An errand's backup model stays here with Privado
While Privado is on, the backup model SHALL NOT take over an errand outside a turn unless it runs on this computer.

#### Scenario: The errand's model fails with Privado on
- **WHEN** Privado is on, an errand's model fails and the backup model is a cloud model
- **THEN** the backup model is not tried and the errand reports the first model's error

### Requirement: An image takes the classification of new artifacts
An image read outside a turn SHALL take the classification new artifacts get, so the existing setting "Classification of new artifacts" decides whether it stays on this computer.

#### Scenario: New artifacts are confidential
- **WHEN** the person set new artifacts to confidential and adds an image to a library with Privado off
- **THEN** the image is read only by a model on this computer

### Requirement: Every errand follows Privado
With Privado on, an errand outside a turn (a title, follow-ups, autocomplete, chat cards and the project notebook, memory extraction, agent routing, drafts, rewrites, translations, search answers, the instructions preview, the API server, the weekly evals, the Reviewer) SHALL NOT go to a cloud model. It SHALL run on the model on this computer nearest to Rápido; with none, a background errand SHALL be skipped without an error and one the person asked for SHALL say so in one sentence.

#### Scenario: A title with Privado on and no model here
- **WHEN** Privado is on, the default model is a cloud model, no model runs on this computer, and a chat's first reply ends
- **THEN** nothing is sent to the cloud model and the chat keeps its provisional title, with no error

#### Scenario: A draft the person asked for
- **WHEN** Privado is on, no model runs on this computer, and the person asks for an agent draft
- **THEN** nothing is sent and the app says that Privado keeps it on this computer and to download a model or turn off Privado

#### Scenario: A model here
- **WHEN** Privado is on, the default model is a cloud model and a local server runs on this computer
- **THEN** the errand runs on the local server's model only
