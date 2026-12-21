# Tasks

## 1. Manifest contract

- [ ] 1.1 Add the optional run-to-version references in `cortex-artifacts` and the published JSON Schema; document the wire fields and limits. Verify equivalent acceptance and rejection of the new shape, unknown fields and earlier manifests with the crate tests and published examples.
- [ ] 1.2 Validate references against the containing manifest. Test dangling versions, inconsistent agent or task identity, conflicting repeated IDs and shared versions for distinct runs. Regenerate TypeScript types and verify the generated diff.

## 2. Store publication

- [ ] 2.1 Save the report subtype, reference and stricter classification under the manifest lock. Test creation, changed and identical reruns, concurrent saves, idempotent retries, conflicting retries and ordinary edits or restores in `cortex-store`. Check the first origin survives and unchanged content adds no blob or version.
- [ ] 2.2 Verify sealed store reopen, interrupted writes and private reruns, including an unchanged head. Confirm confidential or restricted results remain protected from a remote reader and no partial reference becomes visible.

## 3. Routine identity and local lookup

- [ ] 3.1 Carry the routine ID and starting details from the scheduled turn into the stored results. Test two invocations sharing a chat with different model, effort and execution place, a renamed agent and later fallback; verify the original chat snapshot stays unchanged.
- [ ] 3.2 Use the store path for reports and opted-in files and require a successful matching tool result before reading. Exercise denied, unanswered and failed requests, duplicate file names, regular-file, size and count limits and private calendar exclusion in `run_results` tests.
- [ ] 3.3 Add and document exact historical lookup. Reopen after removal of temporary activity and modification of the current head; verify five outputs, `run-report` subtype, distinct versions, deleted artifacts, missing origin and conflicting evidence. Preserve the existing calendar version test.

## 4. Integration

- [ ] 4.1 Exercise a synthetic routine twice in a private Linux profile and check the recorded identities after restart. Record the evidence, untested platforms and remaining R6.20b work in the plan and `track.md` without claiming integration. Check that no UI strings changed or update the catalog and all five translations if needed.
- [ ] 4.2 Run `scripts/openspec.sh validate --all --strict` and the checks listed in CONTRIBUTING.md under Before you push. Record any unavailable checks and verify the scheduled path against R13.4a.
