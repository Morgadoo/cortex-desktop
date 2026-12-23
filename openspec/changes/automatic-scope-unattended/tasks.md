The proposal was accepted on 23 December. One commit per group. The branch starts from `feat/automatic-scope`; both archive in that order.

## 1. The rule

- [x] 1.1 Add the rows of `design.md` D2 to `turn/engine/policy_tests.rs`, with today's answers: routine and messenger, both switches off, each alone, both; then after content from outside, after the website's own pages, and for an action in a machine that says it sends, that it pays, or nothing.
- [x] 1.2 `approval/decide.rs`: `Send` and `Act` under `act_outside` ask once more after content from outside. Extend the property test: with nobody there, no value of the switch lets `Publish`, `Pay`, `Delete`, `Protected`, `Authority` or `Unknown` run, and content from outside never loosens an answer.
- [x] 1.3 `Task.act_outside`, read before each call; the messengers' setting, carried with the turn. `facts.rs`: "Allow changes" leaves `act_outside`, and a stated "sends" does not raise under it. Test a worker, a change of the switch during a run, Plan, and "always ask" on.
- [x] 1.4 Test that `schedule_task`, the wizard, an import and the learning review leave it off, and that no built-in tool, connector or mini app can write it.

## 2. Content from outside

- [x] 2.1 `exposure::outside`: a key for sending, which starts at zero. The first message of a feed routine counts as read. Test mail, page, feed, connector, library document and a worker's reading before a send, each with a counting fake that receives nothing.
- [x] 2.2 Test one website from start to end without a card, two websites, a redirect to another one, and the machine's own screen.

## 3. Payments on a website

- [x] 3.1 `toolkit/webpage.rs`: before a click or Enter under this switch, read the element's label and its form in the page, and stop at a payment. Test with a local page in each of the six languages, a card field, a payment frame, Enter in a card form, and a contact form that is sent. Check that a person's own chat keeps its card and is not stopped.

## 4. Saying it

- [x] 4.1 `StepLeftOut`: the sentences name the new switch; a new one for the payment stop. The report, the notification, Activity and `activity-model.ts` say the same.
- [x] 4.2 Messengers: record what a turn left out and add the sentences to the reply, with `/new` where content from outside is the reason. Test Telegram, Slack and Discord with the stand-in services.

- [x] 4.3 Asking in the messenger (D8): Telegram's messages go to one task in order, a turn it started waits for its card where the setting allows it, and the card goes to that chat with every argument. Test with the stand-in API: a send approved and refused, no answer, a second paired account that gets nothing, a secret, hidden characters, a text that does not fit, a confidential chat, Privado, and the setting off.

## 5. A routine that sent until now

- [x] 5.1 Find them once from the activity log (D6). Test a routine that sent, one that acted on a website, one that asked first, one that only wrote files, one whose worker sent, a cut argument, a cleared log and "always ask" on.
- [x] 5.2 Until the answer, a run waits at that step alone. Test a routine that refuses and continues: the send waits, its other refused steps do not.
- [x] 5.3 The notification at start (once), the row in Routines and on the agent's page, and "Needs you". Saving is the answer; pausing and "Run now" are not.

## 6. The switch

- [x] 6.1 Read `docs/design-system.md`. One row in the routine editor and one, from one function, in the three messenger cards. Shown off and disabled, with the reason, while "always ask" is on. Reword Telegram's "Allow changes".
- [x] 6.2 Run `npm run i18n:catalog`, translate into pt (tu), es, fr, de and ar, and run `npm run check:i18n`.
- [x] 6.3 Journey `automatic-routines`: a routine with the switch off sends nothing and says so; on, the stand-in mail server receives one message; after a document from outside it receives none; one that used to send asks after a restart. Before and after images of the editor, the row, a messenger's card and the result, in light and dark, at 360 px (or the window's least width) and in Arabic.

## 7. Close

- [x] 7.1 Update `docs/network.md`, `docs/architecture.md`, the changelog, `track.md` and the plan (R13.8a2, R13.8a4 and what R13.8b needs). Correct the sentence in `docs/reports/DECISOES.md` that lets R13.8a2 be read as also allowing to publish.
- [x] 7.2 Compare the table of 1.1 with the new answers. Every row that asks less has its requirement.
- [ ] 7.3 Request a security review of the whole diff by someone who did not write it.
- [ ] 7.4 Run `scripts/openspec.sh validate --all --strict` and the checks in CONTRIBUTING.md under "Before you push", with the `automatic`, `automatic-routines`, `everyday` and `live-runs` journeys.
