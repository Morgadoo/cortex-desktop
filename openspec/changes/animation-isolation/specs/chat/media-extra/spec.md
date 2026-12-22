## ADDED Requirements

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
