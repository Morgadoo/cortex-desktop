## ADDED Requirements

### Requirement: A plain question stays plain
A chat turn that answers without making anything SHALL NOT get a list, a check, a review or an added model call from this capability.

#### Scenario: A greeting
- **WHEN** the person writes a greeting and the assistant answers without a tool
- **THEN** the turn ends with that answer after one model call

### Requirement: Added work respects the limits and Stop
Every model call or tool run this capability adds SHALL count towards the turn's existing limits and SHALL end when the person stops the turn.

#### Scenario: Stop during added work
- **WHEN** the turn is continuing on its own and the person presses Stop
- **THEN** no further model call or tool run starts and the finished work is kept

### Requirement: Only the app's notes and the person's words leave a tool's result
While a turn runs, text that a tool, a command, a page, a file or a connector brought SHALL stay in a tool's result, also when it is cut or cleared. Only the app's own notes and what the person typed SHALL be messages of their own. A service that takes only the assistant after a tool's result SHALL get them inside the last result.

#### Scenario: The person writes while the assistant works
- **WHEN** the person sends a message during a turn and the next request follows a tool's result
- **THEN** the message is in the request as the person's own, outside the result

#### Scenario: A page imitates a note
- **WHEN** a tool's result holds word for word what a note of the app's says
- **THEN** it stays in that result, and the only note outside the results is the app's

#### Scenario: A command the app ran
- **WHEN** the app runs the project's tests after the last reply and they fail
- **THEN** the note says so, and what the command printed is in a tool's result

#### Scenario: A service that refuses the order
- **WHEN** a service answers that the roles must alternate
- **THEN** the same request is sent again at once with the text inside the last result, and later requests to that model use that order

#### Scenario: The chat goes on with another model
- **WHEN** a chat with a message sent during a turn continues with a model of the other order
- **THEN** the request holds that message once

### Requirement: A note says who wrote it
The app's notes SHALL say that they come from Cortex and not from the person, and SHALL NOT be saved with the chat. What the person sent during a turn SHALL be marked as theirs. When both are due in the same request, they SHALL be two parts, the person's last.

#### Scenario: A note and the person's message at the same step
- **WHEN** a note is due and the person has sent a message meanwhile
- **THEN** the request ends with the note and then, as a part of its own, the person's message

#### Scenario: A check that is saved
- **WHEN** a run nobody watched is opened and the app had written a check into it
- **THEN** the chat shows it as asked by Cortex, not as the person's message

### Requirement: A cut reply is finished
When a reply ends at the model's output limit, the turn SHALL go on from where it stopped, a limited number of times, instead of presenting the cut reply as the answer.

#### Scenario: A reply cut half way
- **WHEN** a reply is cut at the output limit
- **THEN** the assistant is asked to go on from there in smaller parts, and its next reply follows the first

#### Scenario: A call cut half way
- **WHEN** a reply is cut at the output limit while it writes the arguments of a tool call
- **THEN** nothing of that call runs, and the assistant is told that the call was cut and how to go on in smaller parts

#### Scenario: Every reply is cut
- **WHEN** the turn has gone on as often as it may and the reply is cut again
- **THEN** the chat says that the answer is incomplete and how to get the rest

### Requirement: A long canvas can be read in part
Where a canvas is too long to be shown whole to the assistant, the assistant SHALL be told which lines are missing and SHALL be able to read them, or the places where some text is, without saving a version.

#### Scenario: A change past the part that is shown
- **WHEN** the person asks for a change in a part of an app that is not shown to the assistant
- **THEN** the assistant can read that part and then change it with a targeted edit

#### Scenario: Reading leaves nothing new
- **WHEN** the assistant only reads a part of an artifact
- **THEN** the chat shows it as a step of the reply, with no new card and no new version

### Requirement: A finished page opens in Cortex
In an ordinary chat, a whole page that a turn would leave only in its reply, or only in the chat's work folder, SHALL become an app the person can open in the chat.

#### Scenario: A page that only shows something
- **WHEN** a reply leaves a whole page of at least 3,000 characters with its own style and no script
- **THEN** the chat shows it as an app too

#### Scenario: A page left in the work folder
- **WHEN** a turn ends after writing `index.html` and the script it uses in the chat's work folder, with no canvas made
- **THEN** the chat shows one app made of both files

#### Scenario: A page that is part of a project
- **WHEN** the work folder also holds a project file such as `package.json`, or the chat works in a folder of the person's
- **THEN** the files stay where they are and no app is made

#### Scenario: A page from before the turn
- **WHEN** the turn changes a page that was in the work folder before it began
- **THEN** no app is made of it

#### Scenario: A page over the size limit
- **WHEN** the page is over 1 MB, or the page and its files are over 4 MB together
- **THEN** no app is made of it

#### Scenario: A link out of the folder
- **WHEN** the page, or a file it names, is a link to a file outside the chat's work folder
- **THEN** that file is not read

#### Scenario: A page that needs the internet
- **WHEN** the app loads code from the internet
- **THEN** its card says that part of it may not work, and the assistant is told while it can still change it

### Requirement: An app is used before it is handed over
Before a turn that made an app ends, the engine SHALL open that app out of sight, in the frame the person gets, and give the model its errors, what the frame refused, what the page shows and a picture. It SHALL quote the person's request word for word beside them and ask the model to correct errors first and then close the largest gap, using the app with steps of its own.

#### Scenario: An app that fails as it opens
- **WHEN** the app a turn made throws an error as it starts
- **THEN** the model reads the error with its line before the turn ends, and can change the app

#### Scenario: The model uses the app before it answers the comparison
- **WHEN** the model calls a tool after it was asked what is missing
- **THEN** every later request of the turn still carries that question once, and the saved chat never does

#### Scenario: The model changed the app after the comparison
- **WHEN** the app opens without errors after the changes
- **THEN** the turn ends without another reply of the model
- **AND** only an error as it opens earns a second round, and there is no third

#### Scenario: Something in the app is used
- **WHEN** the model tries the app with steps, such as a click, a held key or code that brings about a late state
- **THEN** it reads what each step did, the errors that followed and a second picture

#### Scenario: An app that opens a dialog of the system
- **WHEN** a step of the trial makes the app print, ask for a file or open another dialog of the system
- **THEN** nothing opens on the person's screen, the trial goes on, and the step says what the person will be asked

#### Scenario: Steps beside the change
- **WHEN** one call makes or changes an app and sends steps for it
- **THEN** the app is saved, then the steps are made, and the result holds both

#### Scenario: More steps than one trial makes
- **WHEN** the model sends more steps than a trial makes
- **THEN** the trial makes the first ones and the report says how many were not made

#### Scenario: The mouse is used away from the middle
- **WHEN** a step presses at a point, or moves the mouse and the next one presses
- **THEN** the press lands at that point, unless the app has captured the mouse
- **AND** a point outside the app fails and says how large the app is

#### Scenario: Two keys at once
- **WHEN** a step holds several keys together
- **THEN** all of them are down at the same time and are let go at its end

#### Scenario: An app wider than its place in the chat
- **WHEN** the app fits the window of the trial and is wider than the card the chat shows it in
- **THEN** the report says by how much and names what reaches past the edge

#### Scenario: A step that does nothing
- **WHEN** a step is made and neither the words nor the picture of the app change with it
- **THEN** the report says so for that step, and otherwise says which words came or how much of the picture changed

#### Scenario: The app gives a file
- **WHEN** a step of the trial makes the app give a file
- **THEN** that step names the file, its size and how it begins, no dialog opens and nothing is saved
- **AND** a file the app offers while nobody did anything is told as refused, as the real frame refuses it

#### Scenario: An app that asks for the mouse without end
- **WHEN** the app asks for the mouse again and again while it has it
- **THEN** the report says how often, and that its handler runs again each time

#### Scenario: A button the person cannot reach
- **WHEN** the app keeps the mouse captured and a step clicks a button by its name
- **THEN** the step fails and says that the person has no pointer to click it with

#### Scenario: An app that draws slowly out of sight
- **WHEN** a step presses a key or the mouse, or waits, in an app that draws twice a second
- **THEN** the step lasts until the app has drawn again, and a press reaches the element that captured the mouse

#### Scenario: A small change to an app
- **WHEN** a turn only changes an app the person already had
- **THEN** the app is opened to see that nothing broke, and the whole comparison is not asked for

#### Scenario: What a trial can reach
- **WHEN** an app is tried
- **THEN** it has no network, none of Cortex's own commands and an empty storage that ends with the trial, and it is closed at the time limit or when the person stops the turn
- **AND** an app from another chat or another turn is refused

#### Scenario: No way to open an app
- **WHEN** the system has no way to open an app out of sight
- **THEN** the turn ends as it did before

### Requirement: What a step makes is there for its next call

When one reply asks for several calls that work on the chat's files or its apps, the app SHALL make them in the order given, so that each finds what the one before it left. Calls that only open or read an app, one after the other, MAY run at once, as may calls to other tools. When one of these calls waits for the person, those after it on the same files SHALL wait too.

#### Scenario: Written, opened and tried in one reply

- **WHEN** one reply writes a page with a program, opens it as an app and tries it
- **THEN** the app that opens and the one that is tried hold what the program wrote

#### Scenario: A call before them waits for the person

- **WHEN** a program that writes a page needs the person's approval, and the same reply opens that page
- **THEN** the page is opened only after the person has answered and the program has ended

### Requirement: The check of an app ends by itself
The check SHALL end when the model answers and its last version opens without a new error. After five minutes, or half of what the app had cost when it was first looked at, whichever comes later, the model SHALL be told to look for nothing more and to answer. It MAY first finish and try once a mend whose cause it has found. A few replies or three minutes later, whichever comes first, it SHALL get no more tools.

#### Scenario: Nothing to mend
- **WHEN** the model uses the app, finds nothing to change and answers
- **THEN** the turn ends with that answer

#### Scenario: A check that goes on
- **WHEN** the check had its share and the model still tries the app
- **THEN** the model finishes at most the mend whose cause it has found, answers with what it knows to be left, and the chat shows no limit card

#### Scenario: The person writes during the check
- **WHEN** a message of the person arrives while the check is running or over
- **THEN** the model works on it with its tools

### Requirement: An app is held against the request before it is handed over
Before a turn that made an app ends with an answer, a reader that sees only the request, the last trials and the answer SHALL say which requested parts are missing and which conditions the request itself sets were never shown. The turn SHALL go on to build what is missing, and SHALL try once a condition that was not shown. The chat SHALL say what is missing or tried. What was only not tested SHALL NOT make the turn go on.

#### Scenario: The answer says that a part is missing
- **WHEN** the request asks for three rooms and the answer says that two are not made
- **THEN** the chat names them, and the assistant builds them before the turn ends

#### Scenario: Only the person has the details
- **WHEN** a page that was asked for has its prices and contacts as examples, and the answer says so
- **THEN** they are not counted as missing, and the turn does not go on because of them

#### Scenario: A condition nobody has shown
- **WHEN** the request says that the work is ready only when all rooms can be finished, and no trial finished them
- **THEN** the assistant is asked once to show it the way a person gets there

#### Scenario: The turn ends before there is an app
- **WHEN** an ordinary chat's turn answers with a step of its plan open and no app made, and the reader finds a requested part missing
- **THEN** the assistant goes on with the plan instead of asking whether to go on
- **AND** a turn in Plan mode, with its plan done, or that did nothing after being told, ends

#### Scenario: Parts are still missing at the end
- **WHEN** the last reading still finds a part missing
- **THEN** the turn ends and the chat says which part is missing

#### Scenario: The reading ends by itself
- **WHEN** the app was read three times, did not change since the last reading, or the work after the first reading cost as much as the work before it
- **THEN** it is not read again

#### Scenario: The reader cannot be asked
- **WHEN** the reader fails, is late or does not answer in the form it was asked for
- **THEN** the turn ends with the answer it has

### Requirement: What an answer states is checked with evidence
Before an ordinary chat's turn ends with an answer that has at least eight figures or five lines of runnable code, the same model SHALL question it beside the chat and check with an isolated program what can be worked out. The app SHALL change only the words named, once their evidence is found in what was printed, sent or seen. The rest of the answer SHALL stay as it was, and the chat SHALL say what was corrected.

#### Scenario: A wrong total
- **WHEN** the answer gives a total of 104 and the program prints 105
- **THEN** the answer the person keeps says 105, nothing else in it changes, and a line of the chat names the correction

#### Scenario: An answer that holds
- **WHEN** the check finds nothing wrong
- **THEN** the answer stays as it was, letter by letter, and the chat says nothing about it

#### Scenario: A correction nobody can show
- **WHEN** a correction names evidence or a number that no program printed and no source gave
- **THEN** it is asked for once more with the reason, and is not made without that evidence

#### Scenario: Nothing to prove
- **WHEN** the answer is a greeting, a fact or advice without figures, or the turn made an app, works in a folder, plans or runs with nobody watching
- **THEN** it ends as before, with no added call

#### Scenario: Code would ask first
- **WHEN** code cannot run isolated here, or the chat's mode asks before it runs code
- **THEN** the check is not made and the person is asked nothing

#### Scenario: The check fails or takes too long
- **WHEN** the model does not answer in the form asked for, two minutes pass, the person stops the turn or sends a message
- **THEN** the answer stays as it was

### Requirement: One answer stands at the end of a turn
When Cortex has the turn go on after a reply and the turn then ends with an answer of its own, the chat SHALL show the earlier reply folded among the steps, as an earlier version of the answer. Copying, exporting and reading the answer aloud SHALL leave it out. An earlier reply SHALL stay as text where no answer followed it, where what followed is less than half as long, or where it is itself only a few words.

#### Scenario: The app was mended after the first answer
- **WHEN** the reply says that the app was not tested, Cortex has it tried and mended, and the model answers again
- **THEN** the chat shows the last answer, and the first one opens from the steps

#### Scenario: The person stops the check
- **WHEN** the person stops the turn before the model answered again
- **THEN** the first reply stays as the answer

#### Scenario: The last word is short
- **WHEN** the model closes the check with one sentence
- **THEN** both replies stay as text

### Requirement: Checking an app does not get in the person's way
The app's card SHALL be in the chat before the first look, the chat SHALL say that the app is being tried, and stopping the turn SHALL end the trial. No look SHALL ask for an approval, and no repair SHALL leave the person with a version that opens worse than an earlier one of the same turn.

#### Scenario: The app is being tried
- **WHEN** the engine opens the app before the turn ends
- **THEN** the person already has its card, reads that the app is being tried, and can stop the turn

#### Scenario: A repair that breaks the app
- **WHEN** the rounds are over, or no reply is left, and the app opens with more errors than an earlier version of the same turn
- **THEN** that earlier version is made current again, the others stay in the history, and the chat says so
- **AND** a version that somebody else saved in the meantime is left alone

#### Scenario: The person has the app open while it is improved
- **WHEN** a turn saves a newer version of an app it made itself
- **THEN** the open panel keeps running the version the person is using and offers the newer one

#### Scenario: The person uses the app in the chat while it is improved
- **WHEN** a turn saves a newer version of an app whose running copy in the chat the person has used
- **THEN** that copy goes on, and the newer version's card offers to run it
- **AND** a copy nobody has used gives way to the newer version

#### Scenario: What the person at the app is told
- **WHEN** the turn tries an app whose running copy is in the chat
- **THEN** the heading above that copy says that the app is being tested and can be used already
- **AND** once a newer version waits, the heading says so and has a button that runs it

#### Scenario: The reply ends while the person uses the app
- **WHEN** the reply ends and the chat draws it anew
- **THEN** the running copy goes on and stays at the same place on the screen
