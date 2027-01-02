# Tasks

## 1. Rust audio and commands

- [ ] 1.1 Connect origin-bound provider inventory and manual consent gates. Assert zero fake requests for Private, changed origins, wake and automatic calls.
- [ ] 1.2 Implement preset pagination, multipart transcription and speech. Test two pages, token cycles, binary and JSON MP3, invalid and oversized responses using fixtures.

## 2. Voice settings

- [ ] 2.1 Add independent advanced selectors and manual actions. Test local defaults, preserved choices, Gabriela and no automatic sending with fake IPC.
- [ ] 2.2 Update the catalog and all five translations; verify with `npm run check:i18n`.

## 3. Integration

- [ ] 3.1 Verify the fake speech round trip and Private refusal on Linux, macOS and Windows and run the checks in CONTRIBUTING.md under “Before you push”.
