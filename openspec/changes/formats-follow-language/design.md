## Decisions

- **One module, and a test that keeps it so.** `core/locale.ts` decides the locale and writes times, dates, numbers, shares and money. A test fails when another module of the app calls `toLocale…String` or makes its own formatter. The formatters are kept, because making one takes far longer than using it and lists write hundreds of times.
- **The language first, the region second.** The interface's language is what the person chose to read. The computer's region only refines it, when it is a region of that language; European Portuguese stays the default for Portuguese, as for its plurals. Arabic keeps the Latin digits that the rest of the interface uses.
- **The clock's hours are asked, not guessed.** `support/system_clock.rs` reads the variables that set how times are written (`LC_ALL`, `LC_TIME`, `LANG`) and the desktop's `clock-format`. That setting counts only when the person changed it: its default says "24h" on every computer. The schema and the key are looked up first, because asking GIO for a missing one ends the program. The command runs on the main thread, as GTK asks.
- **The person's language can start without it.** The page asks once, when it starts, before the first text. When the command fails the language decides alone.
- **Prices in sentences.** Catalogue sentences have slots after a dollar sign (`Budget: ${0}.`), many of them written by the engine in English. The translation layer knows those slots, writes the amount with `money()` and drops the sign that stands before or after the slot in the translation, so no translation has to change.
- **Counts.** `plural()` writes its count as the language does. The reader of counts accepts every grouping and the short forms ("12k", "1,2M"), which it did not: sentences with "12k" stayed in English.

## Layers

`support/system_clock.rs` is in the bottom layer and knows nothing of chats; the command is in `chat/commands`. In the interface, `core/locale.ts` imports nothing but a type, so `core/plural.ts` and `core/i18n.ts` can use it.

No command, file access or model action is added, so there is nothing to approve or sandbox.
