# Tasks: needs-you-messenger

## 1. Plan

- [x] 1.1 Proposal, design, spec and tasks; `openspec validate needs-you-messenger --strict`

## 2. Base: offering a card elsewhere (layer 0)

- [x] 2.1 `chat/base/remote_approval.rs`: `Remote` (ChatState part), `Card`, `Courier`, `irreversible`, tokens, `answer`, `settle` (D1–D4)
- [x] 2.2 `base/approval.rs` and `tools/approvals.rs` offer and settle every card; a messenger decision closes the app's card (D3)
- [x] 2.3 Audit: `Channel`, `by`, `Who` in `decided`, CSV columns (D6)
- [x] 2.4 Tests: replayed, forged and foreign tokens refused; first decision wins; irreversible detection; the audit entry's channel

## 3. Telegram courier (layer 3)

- [x] 3.1 Settings `approvals`, `approveIrreversible`; the loop reads `callback_query`; `call` drops the URL from errors (D7, security review)
- [x] 3.2 `integrations/telegram_approvals.rs`: message, keyboard, edits, callback handling (D2, D5)
- [x] 3.3 Tests against a fake Bot API: no secret or confidential text in the message; only the linked chat answers; irreversible has no buttons by default; edits after settling

## 4. Interface

- [x] 4.1 Telegram card: the two advanced switches, the warning; activity log shows "From Telegram"
- [x] 4.2 Strings in pt (tu), es, fr, de, ar; `npm run check:i18n`

## 5. Verify

- [x] 5.1 Real check: the app on its own Xvfb with a fresh HOME, a fake Bot API; approve from the fake messenger and see the run continue; screenshots
- [x] 5.2 Security review written in design.md
- [x] 5.3 CONTRIBUTING "Before you push", `generate-types.sh --check` (LC_ALL=C), `openspec validate --strict`
