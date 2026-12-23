## 1. Required receipts

- [x] 1.1 Start with synthetic window and CLI tests in short temporary profiles: assert zero dispatch without a key, no plaintext, recovery and chain continuity.
- [x] 1.2 Expose a fallible masked append and add a profile-aware decision helper with tests for hostile addresses, blocked destinations, write failures and local operations.
- [x] 1.3 Surface audit unavailability in both clients and catalogue and translate new strings into pt, es, fr, de and ar.
- [x] 1.4 Test interrupted head promotion, simultaneous processes and retry after losing the profile key. Preserve confidential search hashes without storing search content.

## 2. Policy boundaries

- [x] 2.1 Cover voice transcription, synthesis and streaming, image requests and video evidence and generation. Test one decision per operation, no content and no contact after refusal.
- [x] 2.2 Cover embedding, reranking and remote vector store paths. Preserve existing transfer counts and test that previews and nested checks add no duplicate entries.
- [x] 2.3 Verify the independent surfaces with scoped tests including optional features; record partial R6.11b progress and the R5.10b blocker in the plan and track.

## 3. Verification

- [x] 3.1 After R5.10b lands, verify joint confidential-output behavior and recheck attachment and Hex overlaps; leave this pending on the independent branch. Verified on the combined branch of PR #294 (R5.10b, attachment receipts and Hex together: Clippy, Rust, web, OpenSpec and app journeys) and by the green master CI run 50919417840 after the merge (`37a2aa755`).
- [x] 3.2 Run strict OpenSpec validation, generated command and type checks and the checks in CONTRIBUTING.md under Before you push.
