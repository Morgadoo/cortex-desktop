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

### Requirement: An animation is approved as code
The app SHALL decide whether a call to `make_animation` runs, asks or is refused with the same gate as `run_code`: the approval mode, whether the render is isolated, the user's "Always allow" and whether the run can pause for an answer. The approval card SHALL show the page or scene. A declined or refused call SHALL write nothing, download nothing and start no program.

#### Scenario: Plan mode
- **WHEN** the model calls `make_animation` in Plan mode
- **THEN** the call is refused and no program starts

#### Scenario: No sandbox and nobody watching
- **WHEN** a scheduled run that does not pause for approval calls `make_animation` on a computer without a sandbox
- **THEN** the call is refused

#### Scenario: No sandbox in Auto
- **WHEN** the model calls `make_animation` in Auto on a computer without a sandbox, even with "Always allow" set
- **THEN** the user is asked, and told that the code would run with full access

### Requirement: A render sees only its own folder
Where the sandbox exists, a render SHALL have no network, and SHALL read only the animation's folder, the renderer's files and the system's programs and settings. It SHALL write only to the animation's folder and a temporary folder of its own. It SHALL receive none of the app's environment variables beyond those the renderer needs.

#### Scenario: A scene looks around
- **WHEN** a scene or page tries to read the user's home, another file of the chat's workspace or the app's data, or to connect to a server on this computer
- **THEN** each attempt fails, and the render can still finish

#### Scenario: A link in the workspace
- **WHEN** the animation's folder, the video folder or the drawn video is a link
- **THEN** no video is made and nothing is written where the link leads

### Requirement: The renderer is downloaded apart from the render
HyperFrames and its browser SHALL be downloaded once, before a render and not during it, at a fixed version with checksums for every package, and only when the egress gate allows it. No render in the sandbox SHALL download anything.

#### Scenario: First animation with Privado on
- **WHEN** Privado is on, or its setting cannot be read, and HyperFrames is not on this computer
- **THEN** the call is refused before the user is asked and no program starts

#### Scenario: Downloaded before
- **WHEN** Privado is on and HyperFrames is already on this computer
- **THEN** the animation is drawn in the sandbox without any request

#### Scenario: Privado without a sandbox
- **WHEN** Privado is on and there is no sandbox
- **THEN** neither engine renders, and the refusal says why
