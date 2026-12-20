# Tasks: e2e-in-ci

## 1. A test model and a run of its own

- [x] 1.1 `mock_model.py`: key check, chat completions and Responses (streamed and not), `[mock:fail]`, `[mock:document]` (`canvas`), `/__mock/requests`
- [x] 1.2 `run.sh`: `xvfb-run` then `dbus-run-session`; a Secret Service (`CORTEX_E2E_SECRETS` or gnome-keyring in a throwaway folder); the test model; `profile mock-new` / `profile mock`; `ci` group; app logs to `out/logs/`; temporary profiles removed; `CORTEX_E2E_DISPLAY`
- [x] 1.3 `common.py`: `Journey`, `until`, `reply`, `click_text`, `text_of`, `invoke`, `mock_requests`, `model_calls`; `connect(skip=False)`

## 2. Journeys for the v1 outcomes

- [x] 2.1 `first_run.py`: welcome without jargon, nothing chosen, local and cloud, key checked, profile and last step, first chat answered
- [x] 2.2 `everyday.py`: Privado sends nothing and the message waits; a project's task in Hoje; a failed routine; a document opened from the Biblioteca
- [x] 2.3 Stale journeys: `projects.py` expects the Tasks tab (R4.9); `code-offline` passes as it is

## 3. Fix found by the journeys

- [x] 3.1 `serviceSave` in `core/welcome.ts` keeps a service's address and models when the welcome saves its key; `pages/welcome.ts` uses it; test in `welcome.test.ts`

## 4. CI

- [x] 4.1 "What changed": `e2e` output (code changes and journeys; not documentation)
- [x] 4.2 Job "User journeys (Linux, test model)": packages, cargo and npm caches, `tauri-driver` 2.2.0, Selenium venv, debug build, `run.sh ci`, `out/` uploaded on failure
- [x] 4.3 actionlint on the workflow; the filter run on sample file lists; the job's packages and keyring checked on `ubuntu:24.04`

## 5. Documentation and plan

- [x] 5.1 `CONTRIBUTING.md` "Before you push": how to run the journeys locally; the journeys' README
- [x] 5.2 Plan: V1.1 `[x]`, T5's journeys line, progress log; `versao-pessoal-1.md` blocker 2

## 6. Verification

- [x] 6.1 `run.sh ci` locally: four journeys pass; a journey broken on purpose fails the run (exit 1), then restored
- [x] 6.2 The checks of CONTRIBUTING.md "Before you push", `scripts/check-network.py`, `generate-types.sh --check` (LC_ALL=C), and `openspec validate e2e-in-ci --strict`
