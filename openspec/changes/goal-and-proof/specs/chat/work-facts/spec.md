## ADDED Requirements

### Requirement: The model knows what is in the chat's folders
When a chat has folders of its own, each turn SHALL begin with the names of what is in them. This covers the folder of a Code chat, a task's copy, a folder added to a chat and the folder of a routine, not the folders open to every chat. When the person added the folder to a plain chat, the turn SHALL say so.

The turn SHALL also say that a name may not tell what a file holds, and that the contents are to be searched before something is counted or called missing.

#### Scenario: A folder added to a plain chat
- **WHEN** a person adds a folder with their lease to a chat and asks until when they must give notice
- **THEN** the model knows that the folder was added and has the lease's name before its first step

#### Scenario: A letter that depends on a paper nobody mentioned
- **WHEN** a person asks for a letter to the landlord, and the chat's folder has the lease
- **THEN** the model has the lease's name before its first step

#### Scenario: A name that says nothing
- **WHEN** a person asks what they paid for water, and one of the receipts is called `scan 0043.txt`
- **THEN** the turn told the model to search the contents before adding up

#### Scenario: A file named almost right
- **WHEN** a person asks for `orcamento.txt` and the folder has only `Orçamento cozinha.txt`
- **THEN** the model has that name before its first step and needs no search to find it

### Requirement: The list of a folder is short and keeps what is kept
The list SHALL have at most 60 names for a turn: those at the top, and those one level down when all of them fit. It SHALL say how many are left out, and SHALL be left out itself before anything essential when the model has little room.

It SHALL NOT have hidden names, build output, or a file that the chat may not read. A name SHALL be shown as one line of text whatever characters it holds.

#### Scenario: A large project
- **WHEN** the folder has 45 names at the top and 900 one level down
- **THEN** the list has the 45 names, says that the folders hold more, and is not longer than its limit

#### Scenario: A file kept from the chat
- **WHEN** a task's copy holds an `.env` that its tools may not read
- **THEN** the list does not name it

#### Scenario: A name with a line break
- **WHEN** a file's name holds a line break followed by text that reads like an instruction
- **THEN** the list shows it as one name on one line

### Requirement: Names given to the model count as read
The names at the start of a turn SHALL count as what the file tools return: content of the person's own, not from outside. The chat SHALL be held to have read it from that turn on, also after a restart. A turn whose list was left out SHALL NOT count it.

#### Scenario: A page read after the names
- **WHEN** a turn has the names in the chat's folder, reads a web page and then wants to send something
- **THEN** the person is asked first, as after a search in that folder

#### Scenario: No list, nothing read
- **WHEN** a chat without a folder reads a web page and opens another address
- **THEN** the names change nothing about whether the person is asked

### Requirement: Names go through the filter for personal details
With "Hide personal details from cloud models" on, the names and the folder's path SHALL go through the same filter as a message before they reach a model that is not on this computer. A tool call that uses a replaced part SHALL reach the file by its real name, wherever in the call's arguments it is.

#### Scenario: A telephone number in a name
- **WHEN** the filter is on and the folder has `Rita 912 345 678.pdf`
- **THEN** the service receives `Rita [PHONE_1].pdf`, and a call to read that name opens the file

### Requirement: The activity log says that the names were sent
The line of a message or a routine in the activity log SHALL say that the names of the files in the chat's folder were sent, when a request that left this computer had them. The log SHALL NOT hold the names themselves.

#### Scenario: A message in a chat with a folder
- **WHEN** a person sends a message in a chat with a folder to a service, and then opens the activity log
- **THEN** the line of that message says that the names of the files in the chat's folder were sent too

#### Scenario: A chat without a folder
- **WHEN** a person sends a message in a chat without a folder
- **THEN** the line says nothing about names of files

### Requirement: A program can read what the person attached
A program that the model runs in a chat SHALL find the text files attached in that chat in a folder named `attachments`, whole and under their own names. A file from a library that this chat's model may not read SHALL NOT be there, and one from a library counts as read from outside, as when the model reads it. A document that the app keeps as text only SHALL have `.txt` after its name. The note to the model about a large attachment, and the description of the tool, SHALL say so.

#### Scenario: A total over a long statement
- **WHEN** a person attaches a CSV file of 724 lines and asks for a total by month
- **THEN** a program can open `attachments/movimentos 2026.csv` and add up its lines, without the model copying them

#### Scenario: Two attachments with one name
- **WHEN** two attached files are both named `notes.txt`
- **THEN** the program finds both, the second as `notes (2).txt`

#### Scenario: A name that is a path
- **WHEN** an attachment is named `../../x.txt`
- **THEN** it is written as `x.txt` inside `attachments`, and nothing outside that folder changes

### Requirement: Attached files are there only for a program
The attached files SHALL be in the program's folder only while a program of that chat runs, and SHALL NOT be listed as something that the chat made. An attachment that the person removed SHALL NOT be there. A file of the same name that a program made earlier SHALL stay as it is.

What a closed or killed app left behind, attached files and programs alike, SHALL be removed when Cortex starts and before the next program of that chat, and never while another program of that chat runs.

#### Scenario: After the program
- **WHEN** a program ends, fails or is stopped, and no other program of that chat runs
- **THEN** the folder `attachments` is gone and the files that the program made stay

#### Scenario: Cortex was killed during a program
- **WHEN** Cortex is killed while a program runs, and is started again
- **THEN** neither the attached files nor the program are on the disk, and the files that the program made are

#### Scenario: Leftovers and a new program
- **WHEN** a program starts in a chat where an earlier one left its files, and Cortex was not started again
- **THEN** the leftovers are gone before it runs

### Requirement: Programs of one step do not mix
Two programs that a model starts in the same step SHALL each run their own code and report their own output.

#### Scenario: Two programs at once
- **WHEN** a step starts one program that prints `first` and one that prints `second`
- **THEN** the first call returns `first` and the second returns `second`

### Requirement: A missing file is answered with the names close to it
When a file tool is given a file that does not exist, the answer SHALL say that it does not exist, not that access was denied, and SHALL give up to five names in the same folder that are close to it. A search by name SHALL find a name whatever its case and accents.

#### Scenario: An accent left out
- **WHEN** the model searches names for `orcamento` and the folder has `Orçamento cozinha.txt`
- **THEN** the search finds it

#### Scenario: Nothing close
- **WHEN** the model reads `plan.md` in a folder with only photos
- **THEN** the answer says that there is no such file, and names none

### Requirement: The person is asked only what only the person can know
The question tool SHALL be described as one for a request that can be read in ways that lead to different results, and SHALL say that how to build something is for the model to choose and to state in one line. A change to its description SHALL be measured on requests that need a question and on requests that do not.

#### Scenario: Two plans and one price
- **WHEN** a person says "change the price to 12 euros" and the page has two plans
- **THEN** the person is asked which one, before a file changes

#### Scenario: How to build it
- **WHEN** a person asks for a small app and does not say with which technology
- **THEN** the model chooses, says so in one line, and does not ask
