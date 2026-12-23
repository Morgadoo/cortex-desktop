## ADDED Requirements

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

### Requirement: A program does not carry attached details past the filter
With "Hide personal details from cloud models" on, what a program returns in a chat with attached files SHALL go through the same filter as the message that has them, before it reaches a model that is not on this computer. The program SHALL read the file as it is.

#### Scenario: A program that prints a telephone number
- **WHEN** the filter is on, the attached file has a telephone number and a program prints it
- **THEN** the service receives `[PHONE_1]` in the program's output, and the person sees the number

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

#### Scenario: The names count as read
- **WHEN** a call for a missing file returned close names, and the chat then reads a web page and opens another address
- **THEN** the person is asked first, as after a search in that folder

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
