# The walk: result

Release build of `integration/chat-1226-security`, new profile, `pt_PT`, simple mode, 1366x768,
Claude Haiku 5.5 through an OpenAI-compatible endpoint. Invented data. Picture numbers are those of
the contact sheet the walk produced (kept outside the repository). Seconds are from pressing Enter
to the end of the reply. The harness restarted once and repeated steps 2 to 3, so some chats appear
twice in the pictures, and pictures 01 and 05 show the chat, not the welcome. The interface was driven by clicks: the keyboard-only, ten-minute measure of
row V1.4 was not taken.

| # | Tried first | What happened | Seconds | What would stop them | Pictures |
|---|---|---|---|---|---|
| 1 | Followed the welcome | Four short steps, then a first chat | 1.6 to list models | The model already chosen was one for writing code, among 150; key field below the fold | 01-08 |
| 2 | Typed both questions | Good answers. On the repeat, the web search failed and a card said so and offered a free key | 6.5 and 4.3; 25 when the search failed | Nothing on the first run; the answer then has no source | 09-10 |
| 3 | Asked for the letter, then shorter, then a document | Letter, shorter one, a document with PDF and Word export | 6.5, 2.4, 4.9 | The letter's head said "A escrever" after it was finished; "Criou uma tela"; no "print" button, and PDF is behind an unlabelled icon. The save dialog does not fit this display; Enter saved the PDF (its content was not opened) | 11-19 |
| 4 | Asked for a list to tick off | An app in the chat; items added and ticked; still there after reopening | 14 | It lives in its chat and in "Artefactos": a person has to remember which | 21-22, 37 |
| 5 | + > upload, the bill, then the photo | Right total and date; the note read correctly | 4.0, 2.5 | The chip said `openai/claude-haiku-5-5` and `image/jpeg`; "10 lines" in English | 23-28 |
| 6 | Asked for a reminder and a daily summary | Both made. A run with the internet closed failed and said why; "Continuar" finished it | 4.9, 6.8, 68 | The reply named a page that does not exist ("Agendadas"); the routine stays marked as failed after it was recovered; the reminder's own arrival was checked on the second pass | 29-35 |
| 7 | Closed and opened | Chats, list, routine and reminder were there | 0.9 to open | "Resultados recentes" still said the run failed | 36-37 |
| 8 | Ghost button, then Settings > Private | A temporary chat vanished on leaving. With Private on and no local model, the message was not sent and said so | 4.2 | The ghost button says "Temporário" and nothing about what that means | 39-41, 49-51 |
| 9 | Asked about tomorrow's weather | A right answer from the national weather service | 32 | The line under it said only Wikipedia had been used, which was false | 52 |
| 10 | Chat menu > Eliminar | Gone from list and search; kept 30 days, and said so before deleting | - | Nothing | 42-45, 47 |
| 11 | (during step 6) | "Não foi possível contactar o modelo. Verifica a rede" | - | Nothing | 34 |
| 12 | Settings > Privacy and permissions, then the activity log | The list of who can receive what; the log of every request | - | "OpenAI" for a server that is not OpenAI's; Wikipedia missing; the log speaks of "errand", "turn", identifiers and JSON Lines | 46-48 |

## Second pass, on the build with the fixes

A new profile again. The welcome chose a general model instead of the code model (still a guess
among 150). The chip read "Texto · Claude Haiku 5.5", the file "10 linhas", the letter "Texto".
The privacy summary named the server's address and listed Wikipedia. A reminder set for two minutes
later appeared under "Hoje" at its time (the desktop notification could not be observed here). The
weather search reached the web, so the Wikipedia line was not seen again; its test covers it. The
routine reply named the Routines page, but the model muddled the date of the first run while the
Routines page showed it correctly.

## Fixed in this change

1. The line under an answer says what the search looked in, not what the answer used.
2. The privacy summary names a compatible server by its address.
3. The privacy summary lists Wikipedia when no search service is chosen.
4. The welcome does not choose a model made for writing code.
5. A routine is said to be on the Routines page.
6. A finished block of writing is headed "Texto".
7. An attachment's chip names the model and drops the media type.
8. The line count and the "searched" mark of a sent file are translated.

## Left, by how much it hurts

High:

- The activity log is written for whoever built the app. It is the only place that answers "what
  was sent", and a person cannot read it.
- A routine run that failed and was then finished with "Continuar" stays marked as failed on Today
  and on Routines.

Medium:

- The model can say the wrong day for a routine's first run; the Routines page is right.
- No way to print from a document; export is an icon with no label.
- The button to send after turning Private off, and the model lists, still call a compatible server
  "OpenAI".
- The first search of a long question can fail with no Wikipedia result.
- Temporary chat does not say what it does.

Low:

- "Criou uma tela" for a document; "Artefactos" as the place to find it.
- The list of what leaves the computer does not change while Private is on.
- "Registo em hora local" under the activity calendar.

Already being changed by `feat/ui-rounds-3`, not repeated here: the failed reply's card, step names,
amounts and dates.

## Keyboard only, on `feat/plain-activity-log`

Release build, `pt_PT`, simple mode, Claude Haiku 5.5, a profile with a few chats already in it.
Keys were sent by script to the app without the test driver, so native dialogs opened as they do
for a person. From Today to five correct results:

| # | Result | Keys | Seconds waiting |
|---|---|---|---|
| 1 | Soup and Carnival | type, Enter | 20 |
| 2 | Letter, then shorter and kinder | Ctrl+N, type, Enter, type, Enter | 32 |
| 3 | A list with boxes, one ticked | asked twice (the first reply was plain bullets that it said could be ticked), then 84 Tabs and Space | 41 |
| 4 | Bill and note | Tab, Enter, Enter and the path in the file dialog, once for each file; type, Enter | 16 |
| 5 | A reminder | Ctrl+N, type, Enter | 15 |

The script's own waits and keys stayed under ten minutes, but it types faster than a person and
never looks for a control: **the measure of row V1.4 still needs a person and a clock**, so the row
stays open.

Found and fixed on the way:

- After the first message of a new chat, nothing held the keyboard.
- The same after choosing a file.
- The Export menu could not be reached: it opened without the keyboard in it.

Still in the way:

- **High.** Shift+Tab in the message box changes the permission mode, in a plain chat too, and says
  nothing. There is no way back: something in an earlier reply (a box to tick) is reached only by
  Tab forward through the whole sidebar, 83 presses with a dozen chats and more with each new one.
  Changed afterwards: in a chat, Shift+Tab from an empty box moves back, as it already does to an
  approval card; with something typed, and in Code, it cycles the modes and says which.
- Medium. The model may answer a request for tickable boxes with plain bullets and say they can be
  ticked.
- Low. Follow-up questions are sometimes in Brazilian Portuguese; the title of the file dialog is
  in English.
- Not observed: the reminder's desktop notification.

## Walked again by a script on 30/12/2026

Development build, `pt_PT`, simple mode, 1366x768, Claude Haiku 5.5, a new profile each time, invented
data. The network went through a local proxy that was closed for steps 6 and 11. The twelve wishes of
the script and a check for English left on the screens looked at make thirteen checks.

| Pass | Result |
|---|---|
| First | 10 of 13 |
| Second, with the fixes | 13 of 13 |

The three failures of the first pass:

- **A list to tick off had nothing to tick.** The reply said to tick each item, above plain bullets: the
  app took the boxes out of lists. They are drawn now, can be ticked, and the chat keeps them. In the
  second pass the model wrote four boxes; ticking them is proved by the journey `first-use`, with the
  test model.
- **Without a connection, the card said to press Continue and highlighted "Use another model".** The
  script pressed the highlighted one. Continue is the main button there now, and it brought the answer
  when the network was back.
- **Deleting the chat with the bill** failed because the script looked for the menu in the wrong place.

This does not close row V1.4. It was not a release build, a script types faster than a person and does
not hesitate, and the measure of ten minutes by keyboard still needs a person.
