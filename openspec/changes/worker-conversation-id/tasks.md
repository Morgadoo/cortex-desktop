## 1. Worker ids

- [x] 1.1 `worker_id` and `owner_chat` in `cortex-store`; the worker's conversation uses `worker_id`
- [x] 1.2 `origin_of` gives a worker's artifact its chat
- [x] 1.3 Tests: a worker id is valid and leads back to its chat; a worker of a uuid chat runs and reports; a worker's artifact is its chat's

## 2. Checks

- [x] 2.1 Plan: R3.24
- [x] 2.2 fmt, clippy, tests, typecheck, `measure-plan.py --check`, `openspec validate worker-conversation-id --strict`
