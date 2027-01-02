# Changelog

## [Unreleased]

### Personal version 1

**Coming from the test beta `v0.6.0-beta.3`?** Your chats, projects and settings do not carry over. Cortex sets the old folder aside, offers to open it and starts with an empty profile. Keep a copy of anything you need.

### Added

- Open Performance under your name to see where time went, what requests cost and which steps failed over 7 or 30 days. The monthly breakdown by model and agent is still there.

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

- When the answer to a call is lost, Cortex no longer makes the call again for a server you added by hand, even if that server says the tool only reads. The step fails, and the assistant is told that it may have taken effect and to check first.
- Sync has limits: 25 MB for each file, as before, and now 4 GB for everything in the sync folder. When something there is larger, nothing is changed or deleted, and Settings says why.
- The local API checks the key before it reads a request, and says when a request is too large.
- Cortex's own log says what kind of error a model service gave, with the service's short message, and no longer the whole answer, which could repeat what you wrote. For a hook it says which one and how it ended, and not what it printed.
- "Export all data" leaves out your shared links with their pages, the sign-ins in your agents’ browsers, and the history of the message box. Whoever had the export could use the first two. Settings says what the export holds and what it leaves out.
- The icon beside a link in a reply, and the preview when the pointer rests on it, are fetched only for what the reply really used, such as its search results and the pages it read. Any other link shows a letter and its address, and nothing is contacted. Addresses of your computer and your network are refused, and nothing is fetched through a proxy of the system. Sources no longer lists links that the model only wrote, also in chats you already have.
- In Automatic, the reviewer model that you chose also reads what you wrote earlier in the chat, so a condition such as “ask me before you delete anything” still counts later and after Continue. Only your own words count. Settings say what it reads.
- When you stop a reply, or Cortex closes in the middle of one, each step says what is known: finished, not started, or perhaps done in part. The assistant is told the same, so it keeps what was finished and checks before it does the rest again.
- What you are writing in the answer to a question stays when the chat is drawn again. A long message that you unfolded, “Show everything” on a card that asks for approval, and the keyboard on a button of a message or a card stay too.
- The box for editing a message or an answer stays open when the chat is drawn again, for example when follow-ups arrive. What you wrote, the cursor and the keyboard stay there. If the message was changed or deleted meanwhile, what you wrote goes to the message box.
- A reply no longer ends with nothing to read when the model writes a step as text instead of doing it. Cortex asks for the answer once more, and if that fails too it says what was saved and that the summary is missing.
- When Cortex tries an app it made, it presses buttons and writes text as a person does. It now notices a button that is replaced while you press it and a field that stops taking letters.
- When the last thing Cortex saw of an app it made was an error or a freeze, it tries once to mend it before it answers.
- When Cortex tries an app, it notices a button that does not hear your click because the app keeps writing its label again.
- When Cortex tries an app that loads itself again, what the app saved is still there, as it is for you. It no longer says that your progress is lost.
- The check of an answer with figures or code also runs with models that do not have a medium level of effort.
- “~4,000 € in winter and ~8,000 € in summer” is shown as written. Only text between two tildes on each side is struck through, in answers, documents and exports.
- Run on a block of code asks first on a computer where Cortex cannot isolate the code, and says what the code could reach there. Where it is isolated, it runs as before.
- Importing a skill with the name of one you have asks before it takes its place. Yours stays in your skills under another name, turned off, with its files and earlier versions, and the new one has only its own files.
- With “Never act in these apps” or “Only act in these apps” set, computer use does nothing when the title of the window in front cannot be read, which is usual on Linux with Wayland, and says why. In its own machine, an agent can still open its browser again when no window is open. Without these rules nothing changes.
- Stopping an agent's machine pauses the agent at once. If the machine cannot be stopped, the agent stays paused and without network until you let it go on or restart Cortex.
- Two copies of Cortex on one computer no longer take each other's agent machines for their own.
- Updated the parts of Cortex that run tools in a sandbox and talk to the desktop (`wasmtime` 50.0.5, `zbus` 5.19.2), which had reported mistakes.
- A new code task no longer shows twice in the sidebar when the list loads while the task is being saved.
- A small Word, PowerPoint, OpenDocument, Excel or ZIP file that unpacks to hundreds of megabytes is refused before it fills the memory, also when it is in a folder that a library follows. Cortex says that the file is too large or damaged, and reads the others. A workbook that would fill the memory by itself, such as one with two cells very far apart, is read apart from Cortex and cannot close it.
- When Cortex reads only a part of a workbook, it says so to you and to the assistant: which sheets were cut, at how many rows, and which could not be read. A document in a folder that a library follows stays searchable when its new version cannot be read, and is there once. Excel `.xlsb` files can be attached.
- A web page built in an unusual way no longer keeps Cortex busy for a long time or closes it. Its text is read as before, and when a page still takes too long, the text says that only a part was read.
- A web page you ask for opens in Cortex also when it has no script, such as an invitation or the page of a shop. It used to stay in the chat as code to copy.
- Notes about what happened while a tool ran, such as code that ran without the internet because Private is on, now show in the chat. They were saved and never drawn.
- A list, chat or skill that was damaged on one computer no longer replaces the good one on your others when they sync. Cortex takes the good copy and sets the damaged file aside. If there is no good copy, it leaves the file as it is and says in Settings which one is damaged. The rest syncs.
- With encryption on, starting Cortex no longer breaks what agents use: their browser sign-ins, the packages they installed and the usage statistics. What an earlier version encrypted comes back the first time you open this one, unless the browser had already started afresh.
- With encryption on, the usage statistics no longer keep what you wrote when you rated a reply. It stays in the chat.
- The messages that the message box offers again (Up and Ctrl+R) are now encrypted with your chats when encryption is on. They leave with the last chat that has them when it is deleted for good, and “Delete all chats…” clears them. Confidential chats no longer add to them. What was there is moved the first time you open this version.
- When you delete a chat or a message, the reasons you gave with ratings in that chat also leave the usage statistics.
- A button on a message acts on the message you see. If the chat changed on another device or in another window, Cortex does nothing, says so and shows the chat again. Before, it could delete or edit another message.
- Deleting a message after you pressed Continue now removes the question and the whole reply. Before, half of the reply stayed in the chat. A reply that failed also leaves the screen when you delete it. A box in the first half can now be ticked too.
- Settings now says what encryption leaves out: agents’ browser profiles, with their sign-ins, agents’ homes, with what they install and save, files that code works on, skills and usage statistics. It also names what Cortex itself keeps unencrypted, such as your settings and the index of your notes folder, and any file that could not be encrypted, with the reason.
- If your data is from a newer Cortex, this version no longer changes anything in it, also with encryption on.
- If Cortex can’t set old data aside or write in its folder, it now says why and what to do, instead of starting and leaving chats out of sight later.
- When the assistant wrote a file, opened it as an app and tried it in one step, the app could open without what had just been written. These now happen in their order.
- A list to tick off in an answer has its boxes, and the chat keeps what you tick. They were taken out, so the answer said to tick items that had nothing to tick.
- When there is no connection, the main button of a failed reply is Continue, as its text says, and not “Use another model”.
- While one chat waits for your answer to a question, a new chat still has its message box. It was missing until you went back and answered.
- In Settings, the choice “When a limit is reached” shows its value, and the closed line of advanced options names four settings and counts the others. Why a web search failed is said in the language of the interface.
- The picker that adds documents to a library, and the library made for the files of a project or an agent, are named in the language of the interface. Libraries you already have keep their name.
- What the commands of a code task built, which can take tens of gigabytes, is deleted when the task is archived or cleaned up. What tasks archived before left behind goes the next time Cortex opens.
- In Code with Automatic, a command that only reads no longer asks whether it may change files outside the folder, and a file written after `cd` into a subfolder of the task counts as inside it.
- The assistant can wait for a background command to end, such as a build, instead of pausing for a fixed time.
- The line "No explicit risk detected" no longer follows every group of commands.
- A long file or result that the assistant reads in parts is cut between lines, so an amount is never read in half.
- When a file is not there, the assistant is told so, with the names close to it, instead of "access denied". A search by name finds `Orçamento` when you write `orcamento`.
- If Cortex is killed while a program runs, what the program was given is removed at the next start.
- Archiving a code task or cleaning it up no longer deletes files that Git ignores, such as a `.env` you wrote there, without asking. The question names them and says that no copy is kept. A repository of its own inside the folder is told the same way.
- A `--code` run keeps its worktree when it holds files that are in no commit and not in the report, and says where it is.
- Archiving a code task or cleaning it up no longer loses commits made on a detached HEAD: they get a branch first, and the question names it. If the branch cannot be made, nothing is deleted. A task folder you deleted yourself leaves its commits the same way.
- The question before archiving names the branch that your commits are really on, which may not be the task's.
- An app you are using in a chat is no longer replaced by a newer version when the part you clicked takes no typing.
- The activity log says when it cannot record (no keychain, a full disk, a damaged log) and what to do, and once it can again, one entry says between which times activity is missing. A part that cannot be read is named by its days, an old file that will not go no longer costs a new entry, and a damaged log can be cleared. What cannot be sent for want of a record now says why.
- A routine is no longer stopped because its text names a service, such as one that says not to send emails: only a connection chosen as needed by the routine stops it.
- Sending an edited message takes the old question and answer off the screen at once.
- A reply that was interrupted, continued and finished no longer shows in Activity as interrupted.
- A chat whose first answer was stopped gets its real name after the first answer that finishes.
- A project's reference files show their names again, instead of one letter.
- Dictation says how large its model is and waits for your answer before downloading it, and Settings → Voice has the button.
- Reading aloud no longer sends an answer to a service you did not choose for voice: the computer's own voice reads, and without one you are asked first.
- Setting up a server puts one model forward and says why, with the others behind a button, and the model list shows one entry when Fast, Balanced and Smart are the same model.
- A message from an earlier day shows the day, and a routine made in a chat has a button that opens Routines.
- When the assistant runs two programs at the same time, each one gives its own result. The first could run the second one's code and report that result as its own.
- A window to save a file now opens in the last folder you saved to, or in Documents.
- The tabs of a project page move to a second line instead of being cut off.
- Menus in Arabic are aligned from the right.
- The messages about a folder given to a chat name it instead of showing its whole path.
- In a narrow window, a card in Settings no longer cuts its last button when the translated buttons take one more line.
- A routine run you finish with “Continue” is no longer marked as failed; its history says it failed first.
- A compatible server is named by its address in the model lists and in the button that sends to it, not as OpenAI.
- Temporary chat says what it does where you turn it on.
- What you change in a chat while it answers (sharing, title, model, folders) now stays when the reply is saved. A folder you take off is not read at the next step, and one you add counts from your next message.
- "Reset and restart…" in Settings → General no longer deletes the key that opens your encrypted data. It could lock encrypted chats, artifacts and the activity log for good from the second start after the reset. It now removes only your MCP servers and your email connection, with their saved passwords, as it says. If you pressed it in an earlier version and have not closed Cortex since it restarted, do not close it: turn off Settings → Profile → Encrypt data on this computer, which makes your chats readable without the key. Artifacts and the activity log still need it; open the artifacts you want and copy their contents first. If you already closed it, keep the data folder: a copy of your system's keychain from before the reset can still open it.
- When the key of your encrypted data is missing, Cortex shows one page that says "Your data is locked", why and what to do, instead of an empty app. Nothing is deleted: your chats are still on this computer, and "Try again" opens them once your system's keychain gives the key.
- With Private on, testing a model that is not on this computer in Settings sends nothing and says why, as a chat does.
- When Cortex cannot read your model settings, Private counts as on, and Settings and the message box say why. It used to look off.
- Turning Private on now also stops what was already prepared: the next step of a running answer, a download, a program about to start with the network. The switch is confirmed once the connections of your connectors to servers elsewhere are closed, and saving other settings never turns it off.
- In a chat that uses confidential content, completing what you type, Improve, translation, follow-up questions and library search also stay on this computer. What Cortex cannot read counts as confidential, and a chat it cannot read is no longer answered as a new one.
- A message that refers to something confidential, in a chat with no model on this computer, is no longer sent without it: the question itself could tell. Cortex says why and what to do.
- "Search everything" gives documents and chats to a new chat by reference, and an answer is made from what they hold now, so a confidential one reaches only a model on this computer.
- The key of a model provider or another service belongs to the address you gave it for. When you change the address, Cortex removes the key and asks for one. A key is not sent over HTTP to another computer, on your network either.
- A page, feed or calendar address with a question mark in it, or with a key, is no longer followed to another website when it redirects there. Use the address it leads to.
- When you make a library confidential during a sync, it stays confidential.
- Turning Private on now also counts for connections that were already open: Cortex sends nothing more over live speech, Telegram, Slack, Discord, email and the network of an agent's machine. Turning Telegram, Slack, Discord or email off does the same.
- An answer that uses confidential content is no longer sent to Telegram, Slack or Discord. You get one sentence there that says to open the chat in Cortex. A linked chat that cannot be read is no longer replaced by a new one without a word.
- An approval button in Telegram decides nothing after you turn those approvals off, or while Private is on.
- Read aloud uses this computer's own voice in a confidential chat. If there is none, Cortex says so and does not send the text to a voice service; answers of your other chats are still read aloud.
- What you say in a confidential chat, or with Private on, becomes text only on this computer: dictation, voice chat, and audio or video you attach. If there is no speech model here, Cortex says why, keeps your recording with the message and offers the download. Dictation used to send it to the voice service in a confidential chat.
- What a mini app asks to send follows the class of the app and of its chat. For an ordinary app, the request on Telegram says what it is about, and the activity log shows what was sent; for a confidential one, both leave it out. Before, every app's request counted as confidential, while another line of the log kept the words of confidential ones too.
- A memory or a knowledge page can be confidential, and then only a model on this computer reads it. A new one takes the classification you chose for new artifacts and follows the chat it came from, also after you delete that chat. You see it and change it in Library and in the project, and a chat that looks one up says so and stays on this computer. Memories and pages you already have stay as they are, unless the chat they came from is known and confidential; for pages from before this version it is not known. On a device that still has an older Cortex you no longer see a confidential memory or page there; it is not lost, and it is back once that device has this version. With sync, a new mark counts on your other devices only once they have synced, which can take up to five syncs when both changed something: until then the other device can still treat it as it was. If you delete a confidential one on one device while you change another on a second device, it can come back, still confidential.
- What Cortex wrote in a project's notebook, decisions and tasks follows the chat it came from. When that chat becomes confidential, only a model on this computer gets those sections, decisions and tasks, also after you delete the chat or correct a word. The rest of the project still goes to any model. In a connected folder, the notes tools, the search and the check of rules keep the notes that hold them from a model elsewhere too, also after you rename or move the file. A Code task, a command or another program that opens the folder still reads every file in it. If a notebook or a project's decisions cannot be read, no note of that folder goes to a model elsewhere, and Cortex says why and where to put a good copy back.
- You can choose who may read a project's notebook, decisions and tasks, and your own task list, as you do for other artifacts. What is confidential because of its chat has a badge.
- A confidential task list is read only by a model on this computer, also when you delegate one of its tasks. A model elsewhere can still add a task. A list that cannot be read is no longer taken for an empty one and written over: Cortex says so and leaves it as it is.
- With Private on, the wake word says once why it cannot hear you, and dictation in other apps keeps what you said until you try again or cancel.
- A chat that refers to something confidential, or where a tool read it, counts as confidential in its later messages, in search, in other chats of its project and for other agents. In chats from earlier versions, what the tools read is not known.
- A search that refers to something confidential also stays on this computer in the Libraries page, and for programs that search through the local API.
- When your privacy settings cannot be read, the filter for personal data counts as on and new artifacts are Confidential, and Settings says so. It used to turn off without a word.
- Turning on the filter for personal data, or Private, while an answer is being finished now also counts for the checks Cortex makes of that answer or app before the end. They went by what was set a moment before.
- The filter for personal data and Private are now looked at right before more of the requests that Cortex makes beside a chat.
- What the second reading of a run's changes costs is now counted with the run.
- In a clone without every file (`git clone --filter`), you can push from Cortex after pulling someone else's commits. Git's error used to come instead of the question.
- Making a library confidential deletes the search data that a service elsewhere made for it.
- An imported agent starts without the tools you already have. The window that shows its servers lists them, for you to turn on.
- A connector you turned off is not started or used by anything until you turn it on, except when you sign in to it yourself.
- The key of an API goes only to the address you approved, and only over HTTPS or on this computer. Your email password works only with the servers it was given for.
- Documents and photos you add to a confidential library are read on this computer only. A document extraction server or a model elsewhere no longer gets them, and a file that cannot be read here is named.
- "Hide personal data from cloud models" also covers the summary of a long chat, its title and its project card. Only the messages had it.
- "Hide personal data from cloud models" also covers the calls a model makes to tools, and the tools still get what you wrote. Settings now says what the filter does not cover.
- Turning Private off while Cortex is still checking local models no longer brings back the old warning or hides the Send button.
- In Settings → Profile, what the last sync did is now in your language, and so is the message after a sync. Until the next sync, you see only the time of the last one.
- When a tool of yours cannot be approved, Cortex says in plain words why and what to do. The exact cause is under Details.
- When a changed tool of yours no longer gives the result of its test, “Test and save” says so in plain words. If your system's keychain does not give the key that shows the test is as it was, Cortex keeps the test, marks it as not checked, and asks you before it replaces it.
- In Arabic, a folder's path starts with its first slash. In a narrow window, the buttons at the top of Skills are no longer cut off.
- "Replace this skill?" says which file or address the new skill comes from.
- A notice at the bottom no longer covers what is under it. While it stays, the page, windows and menus end above it, and Tab reaches its button from an open window.
- When a step needs a connection that is off, Cortex says so and where to turn it on.
- The line of a command that failed says so without opening it. One that only found nothing does not.
- A click on a button of the message box or of the bar above the chat no longer gets lost when a reply starts or ends at that moment, and the keyboard stays on the button. If Send turns into Stop under your finger, or Stop into Send, nothing happens.
- The same goes for the list of chats, its menus and the rest of the sidebar. A long list is also drawn again much faster.
- In the window to edit a tool, the test input reads from left to right in Arabic too, and "Testing…" is in your language.
- Tab and Shift+Tab stay in the window that is open, also past a folded section, and go through a menu that is open over it.
- In Arabic, code, addresses and commands in a field read from left to right. A tool's name and description follow the language they are written in.
- In Arabic, the names in the sidebar are beside their icons, and the chats of a project are set in from the right.
- "Always allow" keeps nothing if you turned the connection or the tool off before you answered.
- Setup now points to Settings → Model. New routines have a Create button and keep webhook setup in advanced options. Existing destinations stay visible when you edit a routine.
- The line under an answer no longer says that only Wikipedia was used when the answer also read other pages; it says what the search looked in.
- What leaves this computer now lists Wikipedia, and names a server that speaks OpenAI's protocol by its own address instead of calling it OpenAI.
- The welcome no longer picks a model made for writing code.
- A routine that new items of a feed start counts those items as web content it has read, as it does when it reads the feed itself. After them, changing a file asks first.
- A new routine is said to be on the Routines page, a finished letter is no longer headed "Writing", and attached files show the model's name and a translated line count.
- What Run prints under a block of code stays there while Cortex is open, also when the chat is drawn again or you open another one and come back. Code that is still running keeps its “Running…”. It used to disappear a moment after the reply ended.

See the [release notes in Portuguese](docs/notas-v1.md).
- A menu left with the keyboard closes, and so does one that is open when a window opens. It used to stay on top of that window. After the mode menu is closed with Escape, a number you type goes into the message and no longer changes the mode.
- The card that asks you to allow something says what it is in your language, also for the tools the assistant writes, notes, email, video and your agents. Some cards showed the tool's internal name, as in “Promote tool”.
- “Always allow” for a tool the assistant wrote is for the version you gave it to. A new version that can use the network or write files asks again, and so does one allowed before this update, once.
- A tool you approve can be used in the same reply. The assistant was told that it did not exist until your next message.
- On Linux, only your own account can open the folders where Cortex keeps its settings and its data.
- “Delete all” in Memories says what stays: earlier versions, in Versions, and your pages.

### Changed

- “Usage and context” answers first how full a chat is and what it cost. Under that, a bar shows what your next message carries, in a few groups in everyday words that open to the exact parts. It says when older messages are summed up, and when a model's size or price is not known.
- Before a command runs, Cortex reads the whole of it, as the shell does, to decide whether it has to ask you.
- When the assistant wants to push, the card says which address the work goes to, or that Cortex cannot tell. If the address changes while the card waits, nothing is pushed.
- **Sync between devices: update Cortex on all your devices.** The first sync after updating can leave two versions of something that changed on another device meanwhile: the later one is in use, and Settings → Profile says where the other is. Until every device is updated, something you delete on one with the older Cortex comes back.
- Sync no longer lets an older copy undo or delete newer work. When a chat gets messages on two devices before they sync, you keep both: the second one has “(2)” in its title.
- A new device adds its projects, agents, pages and memories to those you already have, instead of putting its own in their place. The earlier versions of each, and the version of a workflow that you marked as production, stay on every device.
- An artifact or a skill that you delete on one device and change on another stays on both, whole. If an artifact is damaged, Settings → Profile names it, because the contents of the ones you delete can stay, encrypted, while it cannot be read. What is damaged on one device is not sent over the good copy on another.
- With encryption on, a file that is not encrypted is not used until you say so in Settings → Privacy, for example after you put back an old backup. If it holds your model or privacy settings, Private and the privacy filter are on meanwhile.
- A tool you approved waits for your approval again when your system’s keychain does not give the key that shows it is as you approved it.
- A library no longer follows links that lead out of its folder. If a link is in the place of the folder itself, the library’s page asks you to choose the folder again.
- Each project has its own package caches for the isolated commands of Code, so what a command of one project leaves there no longer reaches another. The first build of each project downloads its packages again, and takes more space on the disk. The cache of a project that no command used for 90 days is removed when Cortex starts, and so is the old one that all projects shared.
- In a folder of Code that has another Git repository inside, Cortex asks before each command that could change files, and says why. Only the folder’s own repository is protected from commands. Commands that only read do not ask.
- A long block of code no longer fills the chat while it is written: its last lines show, with a count that grows. Once it is done, its first lines stay and "Show all" opens the rest.
- Settings use everyday names: for example, "Search by meaning" instead of "Semantic search", and "Isolated space for code" instead of "Agent workbench". The search finds each one by its old name too.
- The line that shows a section's advanced options names what is behind it. Terminal, computer use and the tools you always allow are now in Privacy & permissions.
- "Set up" on Commands opens a small window with its switch and the folders it needs.
- One card says which model each profile uses, and the lists of models tell the versions of a model apart.
- Settings that few people need are in "For specialists", at the end of each section.
- The activity log says "a server on this computer" instead of its address. The address is in the full list, with advanced options.
- Settings → Model lists the models of this computer once and says in words how each does here: "Answers fast", "Slow on this computer" or "Does not fit on this computer". Advanced options add the tokens per second.
- Voice has its own section in Settings, and the switches about chats are together in Settings → Chat. The search still finds each one by its old name.
- Every connection is a row with one next step, and it keeps its place once it is set up.
- When an action in Code fails, Cortex says what did not happen and what to do. What Git or the pull request tool said is under "Details", with a button to copy it.
- Automatic asks less for work inside the folder you gave the chat, and always asks before it sends a message or data, publishes, pays or deletes something it cannot put back. Where the work cannot be isolated, one card covers that chat; take it back in Settings → Privacy & permissions.
- After that yes, once the chat reads something from outside, such as a web page or a message, the next command on this computer asks once more and says why. A website you allowed for a chat does the same, and its own pages do not count.
- A routine with "Allow changes" no longer publishes work or changes a connected service by itself. Its result says what it did not do. Choose "Pause and notify me" to approve it while it runs.
- A tool you set to "Ask" in Connections now asks every time, in Automatic too. Turning off "Always allow" for a group sets each tool in it to "Ask", also those that only read. Choose "Allow" for the ones that need not ask.
- Save your routines once if they open a web page named in their instructions: open the routine, check the instructions and press Save. Until then, after a run has read something private and something others wrote, it asks before it opens that page, or leaves it out if the routine is set to refuse. The result then says so. The same goes for a routine the assistant made for you.
- Routines and messengers have a new switch, "Send messages and act on websites". It is off until you turn it on, and "Allow changes" no longer sends anything by itself. With it on, a run still stops before a payment, and before sending something after it has read a page, an email or a document from outside. If a routine of yours sent messages until now, Cortex asks you once, on its row and under Needs you, and holds its messages until you answer.
- In Telegram, with both approval settings on, a chat you started there asks you there before it sends something, and shows the whole message.
- Renamed the app from Lumo Desktop to Cortex Desktop, with the bundle identifier `io.github.morgadoo.cortex-desktop`. Data saved by Lumo Desktop is not carried over.
- The email connection's id is now `email`; an email account set up before must be set up again.
- Every package (`.deb`, `.rpm`, AppImage) now includes the pinned `llama-server`, as the Flatpak did, so built-in models run with no download after installing. The packages are bigger by about 25 MB.
- Encrypted and synced files use Cortex markers (`CRTXREST1`, `CRTXSYNC1`, `.cortex` sync files); files written with the old markers are not read.

### Removed

- The `proton-lumo://` link scheme; links use `cortex://`.
- Error reporting (Sentry), which could send crash reports to Proton when turned on. Failures it reported are now written to the local log that Export diagnostics saves.

## [0.5.9]

### Security

- Security improvements to tool approvals, connectors, credential handling, links and permissions.

### Added

- Connectors: Added an "Always allow" option for tools in settings, which runs the tool without asking even after reading untrusted content and in scheduled tasks.

### Fixed

- macOS: The tray icon now adapts to a dark menu bar.
- macOS: Iframes can navigate again.
- Linux: Dialog messages containing `%` are shown correctly.

## [0.5.8]

### Fixed

- Documents: Native PDF export on macOS.

### Changed

- Connectors: Slack, Google Drive and BigQuery are now experimental and hidden behind a feature flag.
- Search: Refreshed the quick-ask bubble design
- Connectors: SMTP security option now uses `tls` instead of `start_tls`.

### Added

- Connectors: Added research, finance, sales and home connectors.
- MCP: Added a "None (public server)" authentication option for custom MCP servers.

## [0.5.7]

### Fixed

- Windows: Prevented console windows from appearing when running skill scripts.
- macOS: Serialized Keychain access to prevent overlapping credential requests.
- Search: submitted quick ask on press securely.

### Changed

- Connectors: Upgraded Atlassian Rovo v2 MCP endpoint with migration.
- Settings: Clarified that shell commands run without a sandbox.
- macOS: Refreshed dmg layout and background.

### Added

- UI: allow for light and dark themes in desktop settings
- Downloads: in-app notification for file downloads
- Updates: Added loading indicators while checking for updates with Lumo-branded dialogs.
- Menu: Added a Lumo application menu.

## [0.5.6]

### Fixed

- Search: Fixed quick search with prefilled text.

### Changed

- Connectors: Improved OAuth flow initiation and reset behavior.

### Added

- Updates: Added automatic updates and mandatory updates based on a minimum supported version.
- Skills: Added support for skills and plugins, including skills in scheduled tasks and skill scripts that run on the desktop.
- Connectors: Added support for reading images and documents.

## [0.5.5]

### Fixed

- Window: Fixed a vertical split in the Linux window when returning to the foreground.
- Launcher: Added the missing `%u` placeholder to the Linux launcher for deep links.

### Changed

- Connectors: Switched Slack OAuth to a new public Slack app with a custom URI callback.
- macOS: Updated Lumo Desktop to hide from the Dock when its window is closed.
- UI: Polished settings UI elements.

### Added

- MCP: Added more MCP servers to the presets.
- Settings: Added a reset option under General desktop settings, limited to the local account configuration.
- Schedules: Added recurring tasks in Lumo Desktop with OS notification support.
- Telemetry: Added Sentry error reporting.
- Connectors: Added pagination support for tool results.

## [0.5.4]

### Fixed

- Context: Fixed an agentic loop that could get stuck when reaching the maximum context size.
- Reasoning trace: Enabled collapsing tool results on the desktop.

### Changed

- Connectors: Switched to the community Zendesk MCP server using stdio.
- Settings: Made desktop settings accessible from web settings under Desktop app.
- Approval policy: Removed the per-round tool execution budget.

### Added

- Connectors: Added login shell `PATH` resolution for the shell connector.
- MCP: Added Figma to the MCP server presets.

## [0.5.3]

### Fixed

- Composer: Fixed invalid characters appearing in the composer on macOS.
- UI: Added an enablement toggle and improved customization for the Ask Lumo shortcut.
- Window: Fixed drag and drop not working.

### Changed

- Credentials: Migrated Windows secret storage from keyring to DPAPI to work around Credential Manager's 2,560-byte limit.
- MCP: Allowed self-signed certificates for Bridge.

## [0.5.2]

### Changed

- Icon: Updated the Lumo app icon.

### Added

- MCP: Added command resolution from the shell environment for commands such as `npx`.
- MCP: Added Chrome DevTools, Greenhouse, Zendesk, and Grafana to the MCP server presets.
- MCP: Added environment variable support for custom stdio MCP servers.

## [0.5.1]

### Fixed

- Window: Fixed unexpected window repositioning on app startup.
- Artifacts: Enabled the artifact view to open in the app.
- Dictation: Fixed microphone access for dictation on macOS and Linux.
- Links: Fixed external links failing to open in the browser on Linux and Windows.

### Changed

- Connectors: Updated buttons on connector cards in settings to improve usability.

### Added

- Accounts: Added sign-in persistence across app restarts.
- Accounts: Added account switching and separate desktop settings for each account.
- Connectors: Added a Proton Mail Bridge connector for listing, searching, reading, and writing messages.
- Tool execution: Added a continuation prompt when the per-round budget of 10 tool calls was exhausted.
- Menu: Added an About Lumo section to the menu bar and system tray.
- Settings: Added navigation from **Tools → Connectors → Manage Connectors** in the composer to the Connectors tab in settings.
