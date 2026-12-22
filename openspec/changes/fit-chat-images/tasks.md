# Tasks

## 1. Local preparation

- [x] 1.1 Add a bounded webview image preparer. Test dimensions, animation detection, transparent output, orientation, proportional resizing, retries, byte limits and unchanged small images.
- [x] 1.2 Count decoded bytes correctly in the Rust guard. Test valid padding at 8 MiB, oversized and invalid data, and retain the image count and type checks.

## 2. Composer

- [x] 2.1 Share preparation between paste, drop and file selection. Test pending and failed chips, draft and navigation races, removal, selection order and the six-image limit. Translate statuses and errors into pt, es, fr, de and ar and run catalog and i18n checks.
- [x] 2.2 Verify a synthetic image over 8 MiB in isolated Linux WebKitGTK against a loopback model: inspect preview and sent bytes, no call before Send, correct media type, full frame and unchanged source. Capture before/after evidence and document the journey, plan and platform coverage.

## 3. Integration

- [x] 3.0 Verify mixed-file recovery after a real IPC rejection and a single manual retry in the permanent Linux journey. Verify Private image denials for both endpoint kinds and check redacted audit entries with an isolated synthetic credential. Covered by the `draft-recovery` journey (part of `run.sh ci`) and the Rust test `private_image_turn_logs_only_the_selected_destination`.
- [x] 3.1 Check compatibility with attachment receipts, run `scripts/openspec.sh validate --all --strict` and the checks listed in CONTRIBUTING.md under Before you push. Checked with attachment receipts in PR #294; master CI run 50919417840 (`37a2aa755`) passed.
