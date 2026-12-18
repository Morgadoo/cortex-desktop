## 1. Approval card

- [x] 1.1 `chat/approval-title.ts`: the card's question as whole sentences, the assistant's and the agent's, by call and by `computer` action, with the machine when the agent has one (design D1); `approvals.ts` finds the asker from the conversation's agent
- [x] 1.2 `chat/approval-reasons.ts`: `KERNEL_REASONS`, the kernel's reasons as catalog text (design D2)
- [x] 1.3 Tests: `approval-title.test.ts`; `approval-reasons.test.ts` keeps the list in step with `cortex-kernel/src/approval.rs`

## 2. Tool labels

- [x] 2.1 `chat/tool-labels.ts`: labels and icons for every built-in tool, `computer` as "Used the screen"; `chat/transcript.ts` translates the label in step titles and rows (design D3)
- [x] 2.2 Test in `tool-labels.test.ts`; a Ligação's tool keeps its name

## 3. Agent avatars

- [x] 3.1 `ui/avatar-text.ts`: the avatar, or the initial when the system cannot draw the emoji; `avatarPrefix` for plain text (design D4)
- [x] 3.2 Every avatar call site uses them; test `avatar-text.test.ts`

## 4. Repeated transcript

- [x] 4.1 Reproduce: open the agent page during a turn that waits for an approval and come back to the chat
- [x] 4.2 `chat/live-overlap.ts` and `chat-view.ts`: draw a running turn's saved steps only through the live view (design D5); regression test `live-overlap.test.ts`

## 5. Translations and checks

- [x] 5.1 Translate the new strings into pt (with "tu"), es, fr, de and ar; drop the old pieces
- [x] 5.2 Countdown bar under the chat header (design D6)
- [x] 5.3 App check on a private Xvfb with Claude Haiku 5.5 and an agent with a machine on the host's Podman: the card, the reasons, the tool rows, the avatars, the countdown bar (design D6) and no repeated messages; screenshots
- [x] 5.4 Run the checks in CONTRIBUTING.md "Before you push", `generate-types --check` and `bash scripts/openspec.sh validate agent-ui-polish --strict`; all pass
