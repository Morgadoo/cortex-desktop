## Context

The row was built from a table with one list for simple mode and one for advanced mode. Code is used with advanced options on, so it always had the long one.

## Decisions

**One row, in every mode.** Advanced options show more settings; they should not make the same action look different. The actions people use on most replies keep an icon; the others need their names. The actions stay in one list (`ANSWER_MENU` in `chat/simple-mode.ts`), so a test can say that none was lost.

**How to address the person: one line, only where it was seen to matter.** The same recorded request was sent to a small model with ten questions, before and after:

| | said "tu" | said "você" |
|---|---|---|
| Portuguese, before | 4 of 9 | 5 of 9 |
| Portuguese, after | 18 of 18 | 0 |
| The person writes "você" or "o senhor", after | 0 | 8 of 8 |
| Their instructions ask for "você", after | 0 | 7 of 7 |

In German one of four replies said "Sie" before and none after, and "Können Sie…" still gets "Sie". Spanish replies already said "tú". In French the line made a reply say "vous" to a person who had written "tu", so French has none.

**Similar settings only when nothing matches.** An exact search keeps its rule: every word typed is in the setting. When that finds nothing, the settings that hold the most of the words are shown under "Similar settings", comparing the start of each word so that "notificações" finds "notificação". Words under four letters are left out, because "de" and "the" match everything.

**The check covers search words only.** 58 other catalogue strings have no translation because they are identifiers or product names. Search words always need one.

## Risks

- A person used to the icons in Code needs one more click for Edit, Translate or Branch. "⋯" opens at the pointer and lists them by name.
- A model can ignore the line about the form of address. It is a preference, not a rule that something depends on.
