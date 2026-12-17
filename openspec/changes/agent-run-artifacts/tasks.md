# Tasks: agent-run-artifacts

## 1. The envelope

- [x] 1.1 Schema: `origin.agentRun` replaces `agentRunId`; the document example and the invalid fixtures follow (D1)
- [x] 1.2 `cortex-artifacts`: `AgentRun`, `RunTrigger`, `Origin.agent_run`; `agentName` length check
- [x] 1.3 Tests: a run's origin is valid on both sides and round-trips; an unknown trigger and an unknown field are refused

## 2. The run's results

- [x] 2.1 `Agent.results_classification` and `Agent.keep_run_files` (D2, D4)
- [x] 2.2 `automation/run_results.rs`: the report, the kept files, versions on a rerun, classification (D2–D4, D8)
- [x] 2.3 `run_task` takes the trigger; its callers pass it; the run is recorded at its end (D5)
- [x] 2.4 Tests: the report and its origin ("o resultado aparece na galeria com a origem"); a rerun versions; another task gets its own; the report keeps little (no agent, no report: a `Run` needs an agent, so `run_task` records only runs with one); classification from the person, from the agent, and confidential after a confidential chat; files off by default and kept when on; limits

## 3. The window

- [x] 3.1 `GalleryItem.agent_run`; generated types (D6)
- [x] 3.2 `gallery-model.ts`: the card's line, the "Agent runs" filter, `wantOrigin`; tests
- [x] 3.3 `gallery.ts` filter group; agent page "Results" button; the two advanced options in the agent editor (D7)
- [x] 3.4 Strings in pt (tu), es, fr, de, ar; `npm run check:i18n`
- [x] 3.5 The report's labels in the interface language, also in a scheduled run: the backend keeps the language the window is shown in; `ui_text` strings join the catalog; test: a pt interface gives Portuguese headings

## 4. Real run

- [x] 4.1 On an own Xvfb with a fresh HOME and the mock keyring: create a simple agent on claude-haiku-5-5 with a task, Run now, see its report in the gallery with its origin and through Results; screenshots; delete the test agent and artifacts; stop everything by pid

## 5. Checks

- [x] 5.1 CONTRIBUTING.md "Before you push", `LC_ALL=C bash scripts/generate-types.sh --check`, `bash scripts/openspec.sh validate agent-run-artifacts --strict`
