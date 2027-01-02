# Changelog

## [Unreleased]

### Personal version 1

**Coming from the test beta `v0.6.0-beta.3`?** Your chats, projects and settings do not carry over. Cortex sets the old folder aside, offers to open it and starts with an empty profile. Keep a copy of anything you need.

### Added

- “Code packages”, in Code, shows what your repositories use that others made and whether something is known against it, with one next step for each. It is compared on your computer with a list that comes with Cortex: nothing is sent, and what could not be checked is said.
- When Cortex tries an app it made, it also checks that the app fits its place in the chat, and not only a large window.
- When Cortex tries an app and improves it before the end, the chat shows one answer: the last. What it said before opens from the steps.
- Before Cortex hands over an answer with figures or code, it checks with a program what can be worked out, and corrects only what turns out to be wrong. A line under the answer says what it corrected. This happens in Automatic, or where you let code run without asking.
- Sheets calculate. A cell that starts with `=` is a formula: you see its value, you edit the formula, and a change updates the rest. Function names are in English, with commas between values, like `=SUM(B2:B9)`.
- A sheet saved as Excel keeps its formulas with their results, and one imported from Excel keeps the formulas that give the same result here. CSV files hold the values.
- When a formula is wrong, the sheet says which cell and why, and the assistant is told too, so that it can correct it.
- Before Cortex hands over an app it made, it compares it with what you asked for. If a part is missing, it says which and goes on with it.
- Apps and games made in a chat can use three.js for 3D without the internet. It comes with Cortex, as Chart.js and D3 do.
- When Cortex tries an app it made, it can click at any point, press where it last moved the mouse, and hold several keys at once, as a person does.
- A program the assistant runs can read the files you attached, whole. A total over a long table is counted by the program and not copied by hand. The files are there only while the program runs.
- The activity log answers what was sent, to whom and when, in everyday words: one line for each message you send and each routine run. Every entry is still there with advanced options.
- A document's Export menu has Print, and is now under an Export button on the document's card.
- A text a reply sets apart has the same Export button: Word, PDF, Markdown or print, for that text alone.
- With the keyboard alone: the message box keeps the keyboard after the first message of a chat and after choosing a file, and the Export menu can be reached.
- In a chat, Shift+Tab from an empty message box goes back in the page, instead of changing the permission mode without a word. With something typed, and in Code, it still changes the mode, and now says which.
- The welcome explains who receives your messages. Choose a model on your computer or connect a service. You can skip setup and look around first.
- Private shows which local model will answer. If none is ready, your message waits. With the default settings, turning Private off leaves the decision to send with you.
- Today brings together project tasks and work waiting for you. Open a failed routine to see why it stopped, or find a document from a chat in Library → Artifacts.
- More results on Today lists the files a routine run made. Each opens as that run left it, even if you changed it later, and Back returns you to the same button.
- Answers can show a chart, a timer, a clock, a countdown or key figures, drawn by the app from a few values the assistant fills in. Screen readers, Copy and Markdown export read them as text. Settings → Chat → Widgets in answers turns them off.

- When you ask for an app or a game, Cortex now tries it before it says that it is done: it opens it, uses it, and corrects what does not work. You can already use the app meanwhile, and a newer version waits until you choose to run it.
- While Cortex tries an app it made, the chat shows it live: the app, a pointer that goes where each click lands, the keys that are held, and each step in plain words. Afterwards the step lists what was done and what failed, also in chats you already have.
- Settings → Updates shows the version you have, checks for a new one and can check when Cortex opens. The check is off until you turn it on.
- Settings → Model shows what you spent this month, by model and by agent.
- Cortex knows models launched since its last update of the list, such as Claude Opus 5.6: their context, prices and abilities come from a copy of models.dev inside the app. Nothing new is contacted.
- The Automatic mode says what it does: it works in the folders you gave it, and asks before sending, publishing, paying or deleting for good, and when it is not sure. Settings and the message box now call each mode by the same name.
- Delete all your chats at once, in Settings → Privacy & permissions. Undo brings them back, and they stay in Recently deleted for 30 days.
- Go back in a Code folder that is not a code task: “Restore points”, in the ⋯ menu of the chat, undoes a request and the later ones after showing what happens to each file. What you changed since stays. Deleting files by name there no longer asks once the folder is saved, and when it cannot be saved the card says why.
- A chat can change files in a folder you added to it, after you allow it once on a card. The folder’s box in the message box then says “Can change”: from there you go back to before a request, or make the folder read only again.
- The assistant renames, moves and deletes many files in one step, in the folders it may change. It never replaces a file, and you can put them back.

### Fixed

- The icon beside a link in a reply, and the preview when the pointer rests on it, are fetched only for what the reply really used, such as its search results and the pages it read. Any other link shows a letter and its address, and nothing is contacted. Addresses of your computer and your network are refused, and nothing is fetched through a proxy of the system. Sources no longer lists links that the model only wrote, also in chats you already have.
