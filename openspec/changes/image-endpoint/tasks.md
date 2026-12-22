# Tasks

## 1. Image service selection and failure handling

- [x] 1.1 Resolve image capability at the configured API root for both tool declaration and execution, invalidate a choice on server replacement and keep explicit aliases. Rust tests must cover public defaults, lookalike domains, custom prefixes, disabled providers, local image servers and no silent cloud fallback. Document the selection rule in the media layer.
- [x] 1.2 Classify unavailable image operations without echoing provider output. Verify with a loopback fixture that 404 and 405 stop further image requests during the turn, including reworded calls, without blocking a later user retry. Cover successful batches, partial results and unrelated failures.

## 2. Chat and Settings

- [x] 2.1 Preserve the draft before sending in image mode and link directly to the image model field. Test zero sends when unconfigured, double Enter, stale visits, ordinary chat and attachment preservation. Explain explicit aliases and distinguish saved choices from inferred defaults in advanced Settings.
- [x] 2.2 Show safe, actionable image cards for old and new failures. Test missing receipts, provider text, missing input files, Private refusals and successful previews. Regenerate the catalog, translate all new strings into pt, es, fr, de and ar and run the i18n checks.

## 3. Integration

- [x] 3.1 Reproduce the chat-only case and verify explicit generation, route errors, recovery and restart with the isolated Linux app and synthetic loopback services. Capture before/after screenshots, record remaining macOS and Windows checks and update the roadmap and track.
- [x] 3.2 Run the checks in CONTRIBUTING.md under “Before you push”, including strict OpenSpec validation, and review the diff for private data.
