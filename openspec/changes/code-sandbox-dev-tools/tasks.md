## 1. Worktrees

- [x] 1.1 Name headless branches and retain the original diff base. Test creation and cleanup.
- [x] 1.2 Share safe dependency copies, test isolation and opt-out, and translate the advanced repository preference in all five languages.

## 2. Linux command isolation

- [x] 2.1 Support linked Git status and commits; test branch boundaries and hooks.
- [x] 2.2 Mount selected tools and caches read-only and test hidden secrets and offline Cargo builds.

## 3. Verification

- [x] 3.0 Isolate Git metadata, validate publication, restrict tool and dependency exposure, and test cleanup and failure paths.
- [x] 3.1 Update security notes and R3.20; exercise the headless model flow.
- [x] 3.2 Run the Before you push checks in CONTRIBUTING.md and strict OpenSpec validation.

## 4. Second security review (R3.20)

- [x] 4.1 Protect review and staging from task attributes, generated paths, ignore overrides, gitlinks and nested repositories. Exercise host drivers and identity precedence.
- [x] 4.2 Bound private Git storage, stop background writers before review and commit, and make Bubblewrap coverage enforceable.

## 5. Third review (R3.20)

- [x] 5.1 Require fast-forward publication, propagate review errors and preserve literal paths.
- [ ] 5.2 Keep viewing passive, translate the running command notice and bound shutdown before commit, PR, push and merge.
- [ ] 5.3 Require Bubblewrap in Rust CI and isolate hunk restoration from untrusted attributes.
