## 1. Long answers

- [x] 1.1 `request_messages` carries `ask_user` answers whole and does not count them among the results sent in full
- [x] 1.2 `result_content` stores an `ask_user` answer whole; a long result that cannot be saved is cut without a `read_tool_output` note
- [x] 1.3 The question's free-text field is a text area that keeps line breaks
- [x] 1.4 Tests: a ~9,000-character answer reaches every later request whole; every `read_tool_output` note names a saved output that reads back the rest

## 2. Checks

- [x] 2.1 Plan: R3.25
- [x] 2.2 fmt, clippy, tests, typecheck, `npm test`, `measure-plan.py --check`, `openspec validate long-answers-reach-model --strict`
