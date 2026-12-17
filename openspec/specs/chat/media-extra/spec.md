# chat/media-extra Specification

## Purpose

Video generation and animations are an optional build feature, off by default; a build without it neither offers nor mentions them.

## Requirements

### Requirement: Video generation and animations are a build feature

Video generation (`generate_video`) and code animations (`make_animation`) SHALL be compiled only when the build enables the Cargo feature `media-extra`. The feature SHALL be off by default. The app SHALL build, pass its lints and pass its tests both with and without the feature.

#### Scenario: Default build has no video tools

- **WHEN** the app is built without `media-extra` and a chat asks for its tool definitions
- **THEN** neither `generate_video` nor `make_animation` is among them, and a call to either name is answered as an unknown tool

#### Scenario: Build with the feature offers them

- **WHEN** the app is built with `--features media-extra` and a provider that serves video is set up
- **THEN** the chat's tool definitions include `generate_video` and `make_animation`

### Requirement: The interface offers only what the build has

Without `media-extra`, the window SHALL NOT show the video and animation tools in the composer's Tools menu, SHALL NOT list them among an agent's tool choices, SHALL NOT offer the built-in "Image to video" workflow, and SHALL NOT show the "Video model" field in the model settings. With the feature, all of these SHALL appear as before.

#### Scenario: Tools menu without the feature

- **WHEN** the user opens + → Tools in a build without `media-extra`
- **THEN** the list has no "Video generation" and no "Animations" row

#### Scenario: Settings without the feature

- **WHEN** the user opens Settings → Model in a build without `media-extra`
- **THEN** the media card is titled "Images and voice" and has no "Video model" field

#### Scenario: Old clips still play

- **WHEN** a chat made by a build with the feature is opened in a build without it
- **THEN** its clips still show with their player
