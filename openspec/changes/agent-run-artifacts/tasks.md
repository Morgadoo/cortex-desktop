# Tasks: agent-run-artifacts

## 1. The envelope

- [ ] 1.1 Schema: `origin.agentRun` replaces `agentRunId`; the document example and the invalid fixtures follow (D1)
- [ ] 1.2 `cortex-artifacts`: `AgentRun`, `RunTrigger`, `Origin.agent_run`; `agentName` length check
- [ ] 1.3 Tests: a run's origin is valid on both sides and round-trips; an unknown trigger and an unknown field are refused

## 2. The run's results

- [ ] 2.1 `Agent.results_classification` and `Agent.keep_run_files` (D2, D4)
- [ ] 2.2 `automation/run_results.rs`: the report, the kept files, versions on a rerun, classification (D2–D4, D8)
- [ ] 2.3 `run_task` takes the trigger; its callers pass it; the run is recorded at its end (D5)
- [ ] 2.4 Tests: the report and its origin ("o resultado aparece na galeria com a origem"); a rerun versions; another task gets its own; no agent no report; classification from the person, from the agent, and confidential after a confidential chat; files off by default and kept when on; limits

## 3. The window

- [ ] 3.1 `GalleryItem.agent_run`; generated types (D6)
- [ ] 3.2 `gallery-model.ts`: the card's line, the "Agent runs" filter, `wantOrigin`; tests
- [ ] 3.3 `gallery.ts` filter group; agent page "Results" button; the two advanced options in the agent editor (D7)
- [ ] 3.4 Strings in pt (tu), es, fr, de, ar; `npm run check:i18n`

## 4. Real run

- [ ] 4.1 On an own Xvfb with a fresh HOME and the mock keyring: create a simple agent on claude-haiku-5-5 with a task, Run now, see its report in the gallery with its origin and through Results; screenshots; delete the test agent and artifacts; stop everything by pid

## 5. Checks

- [ ] 5.1 CONTRIBUTING.md "Before you push", `LC_ALL=C bash scripts/generate-types.sh --check`, `bash scripts/openspec.sh validate agent-run-artifacts --strict`
