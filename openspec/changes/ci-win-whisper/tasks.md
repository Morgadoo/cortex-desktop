## 1. Windows CI

- [x] 1.1 Select native bindgen for both Windows checks and separate cached artifacts.
- [x] 1.2 Test the workflow and verify that other platforms retain their defaults. No UI strings need translation.

## 2. Verification

- [x] 2.1 Update the plan and run targeted local checks and strict OpenSpec validation.
- [x] 2.2 Confirm both Windows checks in CI and the remaining CONTRIBUTING.md before-push checks before integration. Confirmed after integration, not before it: master CI run 50741472928 (`76d5173fa`) passed both Windows checks and the other jobs.
