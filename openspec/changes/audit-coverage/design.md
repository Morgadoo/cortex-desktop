## Context

`audit::record` masks fields and warns on append failure. `egress::check_in` reads a profile; `check` can skip the gate in tests. Qdrant already logs a remote copy with counts. The pending attachment and Hex changes both touch audio, and R5.10b changes turn dispatch and worker policy.

## Goals / Non-Goals

Use the same profile and encrypted chain for both clients on Linux, macOS and Windows. Preserve existing approval, sandbox, Private and confidential-library restrictions. Add no command execution, user file access, network destination or alternate log.

## Decisions

- Factor the masked append into a fallible layer 0 storage/audit operation. Keep the existing best-effort wrapper for unrelated callers. Checking for a key alone would miss failed writes. Return a localized, content-free error on failure and never dispatch a required operation without a saved receipt.
- In a layer 1 models/egress submodule, combine the existing policy result with a typed operation and a parsed host. Never fall back to a raw address. Use fixed reason codes, retain a refusal even if its append fails, and distinguish permission from confirmed delivery. Local processing keeps its existing policy without a remote receipt.
- Layer 1 multimedia and grounding call this at the last policy boundary before dispatch with the caller's profile. Keep previews free of side effects. Carry Qdrant counts into the same entry. Avoid logging in command wrappers, generic HTTP clients or repeated checks for the same operation. A new destination requires its own check.
- Serialize writers with a stable per-profile OS lock outside the encrypted files. Stage the next sealed head, replace the sealed segment atomically, then promote the staged head. On retry promote only a staged head matching the actual stored tail. Do not remove expired segments before committing the new anchor.
- A keychain failure does not authorize creation of a replacement key. Invalidate the affected profile's in-memory key on lock, preserve the original sealed files, and retry with the existing key. Keep confidential tool hashes separate from raw approval and tool fields, even for search operations.
- Check every published sealed file and live-run log line before installing a key, recovering a lost mode marker or converting a profile. This costs a sequential read at startup but a single valid file is insufficient for a mixed restore. Never promote, delete or rewrite a receipt while checking the profile. Hold the mode lock through publication and revalidate the original snapshot before synchronizing or moving a file.

## Risks / Trade-offs

- A locked key prevents remote work → explain unavailability and test recovery against the original chain in isolated synthetic profiles.
- Optional video builds and nested audio paths can escape default tests → exercise feature-specific paths, including streaming, with counting test doubles.
- Branch overlap → isolate receipt logic and defer joint confidential-output verification until R5.10b is available. Review attachment consent ordering and Hex transport changes again at integration.
