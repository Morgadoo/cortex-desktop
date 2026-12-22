## Measurement

- One sentence goes into the real app's composer, in an empty profile, with one model in every role. Nobody helps. An approval card is answered once and counted as an intervention.
- Prompts and rubrics are files kept outside the repository, one folder each. A working set guides the changes. A reserved set, frozen before the first result, only confirms them. Plain questions guard cost and time.
- Each version runs at least three times per prompt. Pictures are judged without knowing the version.
- **Rule:** a step stays if the mean score rises by more than the spread between runs of the same version on the working set, does not fall on the reserved set, and a plain question takes no more time, tokens or calls. Unclear results are recorded as unclear.

## Decisions

- **Where:** the decision is the kernel's (`finish.rs`, no Tauri); wording and tools belong to `chat/turn/engine/` (layer 2) and `chat/toolkit/` (layer 1).
- **Limits:** the existing cost, time and step limits bound every added step. Stop ends an added step like any other.
- **Safety:** opening a result runs it without network, in the same sandboxed frame policy as the app's own preview. It reads only the chat's own files, so it needs no new approval.

## Results

None yet. Each round adds its scores, spread, cost and verdict here.
