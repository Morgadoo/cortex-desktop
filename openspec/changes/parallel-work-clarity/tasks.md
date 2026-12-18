## 1. Waiting state, end to end

- [x] 1.1 `task_runs.rs`: count open approval cards and a waiting question; `Signal::Resumed`, `Signal::ToolEnded`
- [x] 1.2 `task_slots::UserWait`; the untrusted-content gate marks its task and waits `APPROVAL_WAIT`
- [x] 1.3 Toast and system notification when a background task starts waiting
- [x] 1.4 Tests: two cards and a tool end keep the task waiting; approval before question

## 2. One vocabulary

- [x] 2.1 `core/work-state.ts`: states, words, meanings, queue line, badge tooltips
- [x] 2.2 Sidebar, Code page, board (Interrompida only when needed), Activity (four groups), Agents badge
- [x] 2.3 "Execução da rotina" for a routine's run
- [x] 2.4 Tests: work states, badges, columns, Activity groups

## 3. Per-chat model and mode; Automatic

- [x] 3.1 A chat's model saved with the chat; the composer shows it
- [x] 3.2 A chat's Code mode kept per chat
- [x] 3.3 Real run: Automatic edits and tests with no card in a sandboxed task

## 4. Names and clutter

- [x] 4.1 Slugs transliterate accented Latin letters; tests
- [x] 4.2 Tooltips on truncated names; queue explanation
- [x] 4.3 Raw thinking folded
- [x] 4.4 Model list entries translated

## 5. Same file, new task

- [x] 5.1 `overlaps.rs` and the note in Changes; test
- [x] 5.2 A new task opens its chat

## 6. Journeys, translations and checks

- [x] 6.1 e2e `parallel` journey (mock model: `[mock:command]`, `[mock:slow]`) in CI
- [x] 6.2 Parallel demo again (4 tasks and a routine, gateway models), screenshots and video
- [x] 6.3 Translations in pt, es, fr, de, ar; glossary clean
- [x] 6.4 Plan: R6.24
- [x] 6.5 CONTRIBUTING "Before you push", `scripts/check-network.py`, `LC_ALL=C generate-types.sh --check`, `openspec validate parallel-work-clarity --strict`
