# Script of the walk (written before the walk)

The person: in their fifties, works away from computers, reads European Portuguese only. They use a
browser and a phone. Someone in the family gave them a service address and a key on paper, and told
them "with this you can ask it things". They leave every advanced option off.

What they want in their first two days, in their words. Each step records what they would try first,
what happened, the seconds, and everything that would stop them.

| # | What they want | Done when |
|---|---|---|
| 1 | "I installed it. Make it answer me." | A first reply, in Portuguese. |
| 2 | "How long can soup stay in the fridge? And which day is Carnival in 2027?" | An answer they can trust, and can tell where it comes from. |
| 3 | "Write the building manager a letter about the broken stair light." Then: "shorter and kinder". | The changed letter, found again, and out of the app to print or send. |
| 4 | "Give me a shopping list where I can tick things off." | They add and tick items, and tomorrow they are still there. |
| 5 | "Here is the water bill (a PDF) and a photo of a note. How much, and by when?" | The right figures from both. |
| 6 | "Remind me to take the pill in a few minutes." "Every morning, tell me what I have today." | The reminder arrives; the routine runs; one run fails and says why. |
| 7 | Close everything. Open it "the next day". | The chats, the letter, the list, the reminder and the routine are all there. |
| 8 | "Nobody else should read this." (Private) | Nothing leaves the computer, and it says so. |
| 9 | "What will the weather be tomorrow in Coimbra?" with no search set up | An honest answer, or one clear step to take. |
| 10 | "Delete the conversation with the bill." | It is gone, from the list, the search, and the files. |
| 11 | The internet goes away while they are asking. | They understand, and get going again when it returns. |
| 12 | "Who did my things go to?" | They find what was sent, and to whom. |

## How it is walked

- A release build of the branch, on a virtual Linux display, at 1366×768, with a new, empty profile,
  its own session bus and keyring, system language `pt_PT`.
- The model is Claude Haiku through an OpenAI-compatible endpoint. The key is typed from a file at
  run time and is never printed; the profile and keyring are deleted after the walk.
- The app reaches the internet through a local forwarding proxy that can be closed, for step 11.
- Invented data only: the bill and the note are made for the walk.
- Not possible here: the clock is not moved, so "the next day" is closing and opening the app; a
  packaged install is V1.3L's; no real person takes part.
