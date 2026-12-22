# Tasks

## 1. Local identity and version selection

- [x] 1.1 Return recorded versions on the canvas wire type and eligible routine metadata for a bounded set of agent chats. Document the local contract, regenerate IPC and test two invocations sharing a chat after task history expires, missing reports, conflicting identities and private output redaction in Rust.
- [x] 1.2 Add exact version selection and visit guards to the artifact panel. Test a new head, absent or duplicate version IDs, drafts and late responses, preserving ordinary Library opening and index-based calendar links.

## 2. Result navigation

- [x] 2.1 Keep routine identity separate from live attempts on Activity rows. Recheck Report against the invocation, chat and subtype before opening. Test the wrong task, same-title newer documents, legacy records and deleted results; verify the conversation remains accessible.
- [x] 2.2 Show separate recorded bars for the agent's invocations, preserving access to ordinary chat artifacts. Test the four-output limit, report ordering, equal titles, private rows, filtering and recorded starting values without falling back to current settings.
- [x] 2.3 Share the result controls with Today's Recent results on demand. Check keyboard, pointer, parent event isolation, stale reads, redraws and focus on Back in two separate visits. Translate all changed strings in pt, es, fr, de and ar; run the catalog and i18n checks and inspect compact RTL layout.

## 3. Integration

- [x] 3.1 Add a private Linux app journey and document it: two routines, five outputs, two identical titles, changed heads, keyboard-only navigation from Today and return focus. Repeat after process restart, verify actual content and capture synthetic screenshots. Record results in the plan and track. macOS and Windows interactions are deferred by the owner's decision of 22 December.
- [x] 3.2 Check compatibility with R6.20a and R13.4a, run `scripts/openspec.sh validate --all --strict` and the checks listed in CONTRIBUTING.md under Before you push.
