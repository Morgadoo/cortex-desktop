## RENAMED Requirements

- FROM: `### Requirement: The Flatpak includes the binary`
- TO: `### Requirement: Every package includes the binary`

- FROM: `### Requirement: Elsewhere the binary comes from a pinned, verified release`
- TO: `### Requirement: Without a bundled binary it comes from a pinned, verified release`

## MODIFIED Requirements

### Requirement: Every package includes the binary
Every package of Cortex (the Flatpak, the `.deb`, the `.rpm`, the AppImage, the Windows installers and the macOS app) SHALL include the pinned build of `llama-server` and its libraries: the Vulkan build on Linux and Windows, the Metal build on Apple silicon, and, on Intel Macs, which the pinned release has no build for, `llama-server` built from the pinned commit. The app SHALL use its bundled copy before any downloaded one.

#### Scenario: The Flatpak
- **WHEN** Cortex runs from the Flatpak
- **THEN** it uses the bundled binary and downloads none

#### Scenario: A fresh install with no network
- **WHEN** Cortex is installed from a `.deb`, an AppImage, a Windows installer or a macOS app on a computer with no network, a built-in chat model is in its models folder, and Privado is on
- **THEN** the first message starts the bundled `llama-server` and is answered, and no request goes to GitHub


### Requirement: Without a bundled binary it comes from a pinned, verified release
When the app has no bundled binary (a development build, or an install whose folder was removed), the app SHALL download the pinned llama.cpp release for its platform, only from `https://github.com/ggml-org/llama.cpp/releases/download/<pinned tag>/<pinned asset>`, and only when the user downloads a built-in chat model or sends a message to one. It SHALL refuse the archive unless its SHA-256 matches the pinned value, and SHALL make no network call for the runtime at start-up.

#### Scenario: Start-up
- **WHEN** the app starts
- **THEN** it makes no request to GitHub

#### Scenario: A tampered archive
- **WHEN** the downloaded archive's SHA-256 differs from the pinned value
- **THEN** the archive is deleted, nothing is unpacked, and the error says the file did not match

#### Scenario: A development build
- **WHEN** a build made with a plain `tauri build` or `cargo build` runs a built-in model for the first time
- **THEN** it downloads the pinned release once, verifies it and uses it from then on

## ADDED Requirements

### Requirement: One pin for every build of llama-server
The tag, the archives' checksums and the commit SHALL be pinned in one file, which the app's fallback download, the release build and the Flatpak manifest share. The release build SHALL refuse a prebuilt archive unless its SHA-256 matches the pin, and a source build unless its commit matches. llama.cpp's MIT licence SHALL be listed in the third-party notices, which every package SHALL include.

#### Scenario: A tampered archive at build time
- **WHEN** the release build downloads an archive whose SHA-256 differs from the pin
- **THEN** the archive is deleted and the build stops with the checksum in the error

#### Scenario: A new llama.cpp version
- **WHEN** a maintainer changes the pinned tag in the pin file but not in the Flatpak manifest
- **THEN** a test fails, naming the Flatpak's archive that no longer matches

#### Scenario: The licences in a package
- **WHEN** a person opens the folder of an installed Cortex
- **THEN** it holds `THIRD-PARTY-NOTICES.md`, which names llama.cpp and its MIT licence, and llama.cpp's own licence file beside the server
