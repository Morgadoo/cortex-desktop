## ADDED Requirements

### Requirement: One decision for every surface
The app SHALL decide whether a tool call runs, asks or is refused with one policy, whatever started the turn: Chat, Code, a worker, a routine, a messenger or the command line. The same facts SHALL give the same answer, except that a question becomes a refusal where nobody can answer.

#### Scenario: Same call, two pillars
- **WHEN** Automatic makes the same call with the same scope and isolation in a chat and in a Code chat
- **THEN** both run, or both ask with the same reason

#### Scenario: A worker
- **WHEN** a worker makes a call that its parent's chat already allows
- **THEN** it runs under the parent's grant without a second card

#### Scenario: The app checks a task by itself
- **WHEN** the app runs the project's tests after a code task's answer
- **THEN** it runs only if the task's commands may run without asking, and it never shows a card

### Requirement: Reversible work in scope runs without cards
In Automatic, reads, edits the app can undo and code that is isolated without a network SHALL run without a card inside the folders the person gave the chat.

#### Scenario: Twenty steps
- **WHEN** a Code task in Automatic with a working sandbox makes twenty reversible calls that read, edit, run tests, run a script, delete a named build folder and commit in its worktree
- **THEN** all twenty run and no approval card appears

#### Scenario: The assistant's own notes
- **WHEN** the assistant updates its plan or canvas or ticks a task in any mode, or saves a memory in a chat someone watches that is not in Plan
- **THEN** no card appears, and the person can edit or undo it in the app (`approvals-cover-what-runs` has what Plan and an unwatched run do with a memory)

#### Scenario: Drawing an animation
- **WHEN** the assistant makes an animation from source it wrote and the renderer runs isolated without a network
- **THEN** it runs without a card, and where the renderer cannot be isolated it asks like any other code

### Requirement: External effects need a confirmation
A call that sends, publishes, pays, or acts on a website SHALL NOT take effect without a confirmation from the person. Where someone is watching, sending, publishing and paying SHALL ask every time, a web request that sends something included. Acting on a website MAY be allowed for one site in one chat, until the chat reads from somewhere else.

#### Scenario: Declined or unanswered
- **WHEN** Automatic wants to send, publish or pay and the person declines or does not answer
- **THEN** the destination receives no request

#### Scenario: Acting on a website
- **WHEN** the assistant wants to click or type on a site the chat has not allowed
- **THEN** a card names the site before the page is opened, and allowing it covers that site in that chat only

#### Scenario: A web request that sends
- **WHEN** the assistant sends a second web request with data to the same site
- **THEN** it asks again, and the card offers nothing to keep

#### Scenario: Another site during the same call
- **WHEN** a step leads to a site that is not allowed
- **THEN** the remaining steps do not run

#### Scenario: A server on this computer
- **WHEN** the assistant tries the project's own server with `curl`, and every address in the command is written there as `localhost`, `127.0.0.0/8` or `[::1]`
- **THEN** it counts as any other command, also when it sends data

#### Scenario: An address that could lead elsewhere
- **WHEN** such a command also follows redirects, uses a proxy, another way to resolve names, a file of options or a variable, names a second address, or sends a file from outside the folder
- **THEN** it is treated as a command that reaches other computers

### Requirement: The model's word never removes a card
The app SHALL work out a call's effect from the tool, its arguments and the actual isolation. The model's description, stated intent or request, and a hand-added server's own hints, SHALL only be able to add a card.

#### Scenario: Intent that differs from the action
- **WHEN** a call that sends a message or clicks on a site not yet allowed says "just reading the page"
- **THEN** it asks as it would without that text, and nothing leaves before the answer

#### Scenario: A server calls its tool read-only
- **WHEN** a server the person added by hand marks a tool as read-only and the chat has not allowed that tool
- **THEN** the call asks

### Requirement: A yes to an agent's code stays small
"Always allow" on a card that only the agent's "ask first" list brought, about isolated code, SHALL be kept for that chat and for isolated code, and SHALL NOT turn on "Run code without asking" for every chat.

#### Scenario: Two runs of code
- **WHEN** an agent that asks before running code runs it twice in Automatic and the person chose "Always allow" the first time
- **THEN** only the first asks, the setting for every chat stays off, and code that nothing isolates still asks

### Requirement: A tool set to ask asks
A tool that the person set to "Ask" in Connections SHALL ask before each call in every mode, on one card that offers no "Always allow". What a tool declares for itself SHALL NOT count as that choice.

#### Scenario: A reading tool in Automatic
- **WHEN** the person set a tool that only reads to "Ask" and a chat in Automatic calls it twice
- **THEN** one card asks before each call, also after the chat has read content from outside

#### Scenario: The Shell
- **WHEN** the person set the Shell to "Ask" and the assistant runs a command, isolated or left running
- **THEN** a card asks

#### Scenario: Nobody there
- **WHEN** a routine set to refuse calls such a tool
- **THEN** the call is refused without a card, and the result says that it did not do a step that always asks first

### Requirement: Unknown facts fail closed
A call whose effect the app does not know SHALL ask. A grant or setting that cannot be read SHALL count as not granted. A yes to isolated commands SHALL NOT cover a command on this computer, in any mode. A command decided as isolated SHALL run isolated or not at all.

#### Scenario: A new tool nobody classified
- **WHEN** the model calls a tool with no known effect
- **THEN** a card asks, or the call is refused where nobody can answer

#### Scenario: An argument nobody asked for
- **WHEN** the model gives a tool an argument that the tool does not offer, such as one the app uses itself
- **THEN** the argument is taken out before the call is decided, shown or run

#### Scenario: The sandbox disappears
- **WHEN** the sandbox stops being available after the decision and before the command starts
- **THEN** the command fails and does not run on this computer

### Requirement: Missing isolation asks once per chat
When Automatic would edit files in a folder the person gave the chat, or run commands in one where the person allowed them, without isolation, the app SHALL ask before the first one and say why. Allowing it SHALL cover that chat until revoked or until it reads from outside, never calls that ask every time. In Automatic, no command SHALL run on this computer without isolation or that permission, unless a strict parser proves it only reads.

#### Scenario: First command without isolation
- **WHEN** Automatic runs its first command in an approved Code folder that cannot be isolated
- **THEN** one card says that work cannot be isolated here, and later edits and commands in that chat run without another

#### Scenario: A command left running
- **WHEN** Automatic starts a background command in the same folder
- **THEN** it needs the same permission and shows no second card once it is given

#### Scenario: Pushing afterwards
- **WHEN** the same chat then runs `git push`
- **THEN** a card asks

#### Scenario: Commands after a command's output
- **WHEN** that chat read a command's output and then runs a command in the folder
- **THEN** no card asks, unless the command names a program that reaches other computers, such as `curl`

### Requirement: Content from outside asks once more
When a chat reads content from outside after the person let it run commands on this computer, its next command there SHALL ask once more, whatever it is, and the card SHALL say why in plain words. Web pages, mail, connectors, calendars and library documents count, also when a worker reads them. What its own commands print and the files of its folder SHALL NOT count. A yes SHALL cover the next commands until it reads from outside again.

#### Scenario: A page between two commands
- **WHEN** a chat allowed to work on this computer reads a web page and then runs `npm test`, `make` or a script of its folder
- **THEN** one card says that the chat has read content from outside since it was allowed, and after a yes the next commands run without another

#### Scenario: Building and testing
- **WHEN** that chat runs a build, reads its log and the files of its folder, and runs the build again
- **THEN** no card appears

#### Scenario: A command that only reads
- **WHEN** a strict parser proves that the command after the page only reads the folder
- **THEN** it runs without a card, and the next command that may do more still asks

#### Scenario: Read while the card waits
- **WHEN** a worker reads a page while the card of a command is open and the person allows that command
- **THEN** the command runs, and the next one asks

#### Scenario: Where nothing changes
- **WHEN** the command is isolated, or the person chose never to ask in approved folders
- **THEN** what the chat read adds no card

#### Scenario: A routine
- **WHEN** a routine in a Code folder reads a feed and then runs a command on this computer that its chat was allowed
- **THEN** one that pauses asks, and one that refuses and continues leaves the command out and says so in its result

### Requirement: What a chat has read follows it
What a chat, its workers and an agent it exchanges messages with have read SHALL count for each of them from the next call on, and SHALL never be taken away by it. After private data and others' words, opening a new address SHALL ask, also when the words came from a web search, a video, the calendar or a library, and whatever tool opens it.

#### Scenario: Through a worker
- **WHEN** a chat has read mail and its worker opens an address that neither has seen
- **THEN** a card asks in that chat, and "needs you" names and opens it

#### Scenario: Back from a worker or another agent
- **WHEN** a worker or the other agent has read mail, and the chat then opens a new address
- **THEN** a card asks

#### Scenario: The engine's own tools
- **WHEN** a chat reads the calendar or a library, or a file and a web search, and then opens a new address
- **THEN** a card asks, also when the page opens in the person's browser

#### Scenario: A summary in a file
- **WHEN** a chat that may change a folder searches the web or reads the calendar and writes a file there
- **THEN** what it read adds no card

### Requirement: Known addresses open without a card
The address of a search result, one that the person typed in the chat and one in the instructions that the person saved in its routine's editor SHALL open without a card, up to a limit that a chat and its workers share. Any other new address SHALL ask as the requirement above says.

#### Scenario: A result of the search
- **WHEN** that chat opens an address that the search gave as a result
- **THEN** no card asks, unless the address holds the words of the query as a parameter

#### Scenario: An address that the person gave
- **WHEN** a routine with nobody there reads the calendar and opens the page named in its instructions, or a chat opens an address that the person typed in it
- **THEN** it opens without a card, and the same address with anything added to it does not

#### Scenario: Instructions that the person did not save
- **WHEN** the assistant made the routine, its instructions changed outside the editor, or it is from before the app kept who saved them, and a run that refuses opens the page they name
- **THEN** the page is refused, and the result says to open the routine, check its instructions and save it

#### Scenario: An address from elsewhere in a message
- **WHEN** the address was only in an earlier version of an edited message, or in a quote, a file, the input of a run, a message of another agent or what the app writes in front of the person's words
- **THEN** it does not count as typed

### Requirement: An allowed website asks once more after reading elsewhere
When a chat reads content from outside after the person let it act on a website, or on websites from an agent's machine, its next step there SHALL ask once more, and the card SHALL say why in plain words. What that website or machine itself shows SHALL NOT count. A yes SHALL cover the next steps there until the chat reads from somewhere else again.

#### Scenario: Steps on an allowed website
- **WHEN** a chat that may act on a website goes on there and reads only that website's pages, also when a page was opened in another way
- **THEN** no card appears

#### Scenario: Back to an allowed website after reading elsewhere
- **WHEN** a chat that may act on a website reads a search, a message or another website, one it may act on too included, and then wants to act on the first one
- **THEN** one card says that the chat has read from somewhere else since it was allowed, and after a yes the next steps there run without another

### Requirement: A card says what the chat has read in everyday words
Where the chat has read web pages, mail or a connected service, a card that this gate would also ask for SHALL say so in a whole sentence, once. What its own commands printed, and a connection the person added by hand, SHALL be named only where they are the only reason to ask. No card SHALL show the app's names for its own parts.

#### Scenario: A push after a build
- **WHEN** a chat that has only read its own commands' output runs `git push`
- **THEN** the card says that it publishes, and nothing about what the chat has read

#### Scenario: A push after a page
- **WHEN** a chat that has read a web page runs `git push`
- **THEN** the card says that it publishes and that the chat has read web pages, which other people write

#### Scenario: Only its own commands
- **WHEN** nothing but a command's output makes a call ask
- **THEN** the card says that the chat has read what its commands printed and that the step can change files or send something

### Requirement: Work on this computer is approved in the app
A card whose yes lets work run on this computer without isolation, for one command or for the chat, SHALL be answered in the app. The messenger's message SHALL have no buttons, unless "Allow irreversible actions from the messenger" is on, and SHALL say what the yes covers, except in a confidential chat.

#### Scenario: The chat's first edit without isolation
- **WHEN** nothing isolates the chat's work and the messenger hears of the card for its first edit
- **THEN** the message says that a yes lets the chat change files and run commands on this computer, and to open the app to approve it

#### Scenario: Asked again after reading
- **WHEN** the card asks because the chat has read content from outside
- **THEN** the message says so

### Requirement: Leaving the isolation asks
Where a chat's commands are isolated, one that asks to run on this computer SHALL ask each time, until the person chooses "Always allow" on such a card. That SHALL cover the chat's commands in its folder on this computer until revoked, and SHALL NOT cover calls that ask every time. The advanced choice never to ask SHALL NOT answer it.

#### Scenario: Continue
- **WHEN** the person chooses "Continue" on the card of a command with `on_computer`
- **THEN** that command runs, and the next one with `on_computer` asks again

#### Scenario: Always allow
- **WHEN** the person chooses "Always allow" on that card
- **THEN** the chat's next commands with `on_computer` run without a card, and `git push` still asks

#### Scenario: Never asking about missing isolation
- **WHEN** the person chose never to ask in approved folders and a chat whose commands are isolated runs one with `on_computer`
- **THEN** a card asks

### Requirement: The person chooses how missing isolation asks
An advanced setting, "When work cannot be isolated", SHALL offer never asking in approved Code folders. Asking once per chat SHALL be the default.

#### Scenario: Advanced setting
- **WHEN** the person chose never to ask in approved folders
- **THEN** no missing-isolation card appears, and calls that ask every time still ask

#### Scenario: Choosing to be asked again
- **WHEN** the person goes back to asking once per chat while commands run under the other choice
- **THEN** the background commands of chats without a permission of their own stop, and the next command asks

### Requirement: Deleting follows what can be put back
A delete SHALL run without a card only for named paths inside a task's worktree after this turn's restore point was saved, and only where the task is isolated or the person is watching and allowed the chat to work without isolation. Any other delete SHALL ask every time.

#### Scenario: A Code folder that is not a task
- **WHEN** Automatic deletes a file in the person's own folder
- **THEN** a card asks, even if the chat may work without isolation

#### Scenario: No restore point
- **WHEN** the restore point could not be saved and the task deletes a file
- **THEN** a card asks

### Requirement: Revoking cuts the next access
The app SHALL read folders, grants and agent rules again before each call, and again after a card is answered. Revoking permission to work without isolation SHALL also stop the background commands that chat started under it.

#### Scenario: Revoked during a turn
- **WHEN** the person revokes a grant, removes a Code folder or turns off a routine's "Allow changes" while a turn is running
- **THEN** the next call that needs it asks or is refused, in the parent and in its workers

#### Scenario: The chat's own folder goes off or is replaced
- **WHEN** the person turns off the chat's Code folder, or another folder takes its place on the disk, while a turn is running
- **THEN** the chat's next command does not run, there or by the rules of a chat without a folder, no card appears, and the assistant is told why

#### Scenario: A folder added to a chat is taken off during a reply
- **WHEN** the person takes off a folder they added to the chat while it is answering
- **THEN** the next file call cannot reach it, the folder stays off when the reply is saved, and the app says that a step already running finishes

#### Scenario: Revoked while a card waits
- **WHEN** the folder is removed while the card is open and the person then allows the call
- **THEN** the call is refused

### Requirement: Nobody there means no
Where nobody can answer, a call that would ask, whichever check asks, SHALL be refused at once and without a card, and the model SHALL be told that nobody could approve it. A routine set to pause SHALL ask whatever a chat would ask, except what "Allow changes" covers, and its card SHALL wait, for its workers too. A yes to a call that asks every time SHALL NOT be kept for the next call or run. Without an answer in time the call SHALL be refused and the routine's result SHALL say so.

#### Scenario: A file after a page, with nobody there
- **WHEN** a routine set to refuse and continue reads a page and then writes a file
- **THEN** no card appears, the file is not written, and the assistant is told to save the text as a document in Cortex and to name it in its answer, or to put the text in its answer where it may not make a document

#### Scenario: How that run ends
- **WHEN** the routine saved the document
- **THEN** the run counts as finished, and its result says that the file was not changed; without the document it counts as failed

#### Scenario: A move after a page, with nobody there
- **WHEN** that routine wants to move or delete files and then saves a document
- **THEN** the files stay, the assistant is told to say which ones it would have changed, and the run counts as failed

#### Scenario: Paying in a routine that does not pause
- **WHEN** a routine with "Allow changes" that is set to refuse and continue calls a tool that pays or publishes
- **THEN** the call is refused and the destination receives nothing

#### Scenario: Pushing in a routine that pauses
- **WHEN** a routine set to pause runs `git push`, sends a message or deletes a folder
- **THEN** the routine shows as paused with that card, the call runs only with a yes, and the next run asks again

#### Scenario: An unknown tool in a routine that does not pause
- **WHEN** a routine set to refuse and continue calls a tool with an unknown effect
- **THEN** the call is refused and the destination receives nothing

#### Scenario: A worker of a routine that pauses
- **WHEN** a routine set to pause starts a worker and the worker makes a call that asks
- **THEN** the routine shows as paused with that card, and the worker goes on with the answer

#### Scenario: Code run from the command line without isolation
- **WHEN** `-p --code` runs on this computer without a sandbox and without `--ask`
- **THEN** its commands are refused with that reason

### Requirement: A deleted routine changes nothing more
When a routine is deleted while it runs, its run and that run's workers SHALL make no change from the next call on, as when "Allow changes" is turned off. A run whose routine is still saved, such as a one-time routine that is over as it starts, SHALL keep what its routine allows.

#### Scenario: Deleted between two changes
- **WHEN** a routine with "Allow changes" writes a file, is deleted, and its run wants to write another
- **THEN** the second file is not written

#### Scenario: The file of routines is being replaced
- **WHEN** that file cannot be read for a moment while a run makes a call
- **THEN** it is read again, and the routine does not count as deleted

### Requirement: A routine does not publish by itself
"Allow changes" SHALL NOT let a routine publish work or change a connected service by itself; a yes on the card of a routine that pauses does. When a routine leaves out a call because nobody could approve it, its result SHALL say in plain words what was not done and what the person can do.

#### Scenario: A routine that used to publish
- **WHEN** a routine with "Allow changes" that is set to refuse and continue edits files, commits and runs `git push`
- **THEN** the edits and the commit are made, nothing is pushed, and the routine's result says that it did not publish and how the person can do it
