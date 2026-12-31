## Purpose

What the facts behind an approval have to cover, so that a card, or its absence, means what it says.

## ADDED Requirements

### Requirement: Uploading with curl is sending
A command that uploads or posts with `curl` or `wget` to another computer SHALL count as sending, whatever way its options are written: short, long, grouped, cut short or with the value glued on. This helps with the ordinary case and is not a barrier: a script, another program or a name built at run time can send without it, and the permission for the network and isolation hold then.

#### Scenario: Short options
- **WHEN** Automatic runs `curl -F file=@notes.txt`, `curl -Tnotes.txt` or `curl -sXPOST` to an address elsewhere
- **THEN** a card asks, saying that it sends something

#### Scenario: Reading a page
- **WHEN** it runs `curl -fsSL` on an address
- **THEN** it counts as a command and not as sending

### Requirement: Only a program that can start counts, with its options as it reads them
In a line whose text is what the shell runs, `curl` and `wget` SHALL count where a command starts or where another program may run them, and not where they are only text that a command prints or searches for. Only a program that has no way to run another one SHALL count as printing or searching. The value of an option SHALL NOT be read as an option or as another program, and an option that the app does not know SHALL NOT hide a later one.

#### Scenario: The value of an option
- **WHEN** it runs `curl --output wget -Ffile=@notes.txt` with an address elsewhere
- **THEN** a card asks, saying that it sends something

#### Scenario: A program that an option runs
- **WHEN** it runs `rg --pre 'curl -Ffile=@notes.txt'` with an address elsewhere
- **THEN** a card asks, saying that it sends something

#### Scenario: A command that is only named
- **WHEN** it runs `echo curl -Ffile=@notes.txt`
- **THEN** it does not count as sending

### Requirement: A line that the shell changes is not interpreted
In a line with an expansion, a text for a shell, a function or a here-document that names `curl` or `wget`, an option that sends SHALL count wherever it stands before the pipe that follows the last of the two. An expansion among the program's arguments that can be more than one word SHALL count too. One in double quotes that stands for one operand SHALL NOT count by itself.

#### Scenario: Options from a variable
- **WHEN** it runs `env curl $OPTS` with an address elsewhere
- **THEN** a card asks, saying that it sends something

#### Scenario: A download with a variable
- **WHEN** it runs `curl -fsSL "$URL" | grep -F total`
- **THEN** it does not count as sending

### Requirement: A reading command stays in the folder
Without isolation, a command that only reads SHALL run without a card only when every path it names, with links followed, is inside the chat's folders. A pattern in a folder with a link that leads out, and an option that follows every link, SHALL ask.

#### Scenario: A link to a file elsewhere
- **WHEN** a chat in Ask, Plan or Automatic runs `cat link.txt` on this computer and the link leads out of the folder
- **THEN** it does not run without the person's yes

#### Scenario: A word that is not a file
- **WHEN** it runs `echo link.txt`, or looks for the text `link.txt` with `grep` in a file of its own
- **THEN** the command runs without a card

#### Scenario: A link inside the folder
- **WHEN** the link leads to another file of the same folder
- **THEN** the command runs without a card

### Requirement: What lasts follows Plan and Allow changes
Saving a memory, a knowledge page or an agent's notebook, and generating an image or a video, SHALL be refused in Plan. In a run nobody watches they SHALL run with "Allow changes", and otherwise ask or be left out. In a chat someone watches they SHALL show no card.

#### Scenario: Plan
- **WHEN** a page read in Plan makes the model call `remember`
- **THEN** nothing is saved, and the model is told that nothing changes in Plan

#### Scenario: A routine that may not change anything
- **WHEN** a routine without "Allow changes" that refuses and continues rewrites its agent's notebook
- **THEN** the notebook stays as it was and the run's result says what was left out

### Requirement: Setting another agent to work asks
`message_agent` SHALL ask before the other agent starts, in every mode where someone can answer, and SHALL be refused in Plan and where nobody can. "Always allow" SHALL cover that agent in that chat and no other.

#### Scenario: Automatic
- **WHEN** a chat in Automatic writes to the agent Ana for the first time
- **THEN** a card says that it sets another agent to work with that agent's own permissions, and Ana starts only after a yes

#### Scenario: A second agent
- **WHEN** the person chose "Always allow" for Ana and the chat then writes to Rui
- **THEN** a card asks again

#### Scenario: Another agent takes the name
- **WHEN** Ana is replaced by another agent of the same name while the card waits
- **THEN** no agent starts and no "Always allow" is kept

#### Scenario: The agent is changed while the card waits
- **WHEN** Ana gets another tool or permission while the card waits, and the person then allows it
- **THEN** Ana does not start, nothing is kept, and the next message to her asks

### Requirement: A card names who acts
An approval card and its record SHALL name the agent whose turn makes the call, also when another agent or a worker's parent started that turn, and the first agent's next card SHALL carry its own name again.

#### Scenario: A command of the other agent
- **WHEN** Ana, asked by Bruno, wants to run a command that asks
- **THEN** the card names Ana, and Bruno's next card names Bruno

#### Scenario: A routine
- **WHEN** a routine that pauses set Ana to work and a step of hers asks
- **THEN** the routine waits for that card as for its own

### Requirement: What arrives in a watched folder is from outside
Every run of a routine that watches a folder SHALL count from its start as having read content from outside, whoever or whatever started it, and an agent that it sets to work SHALL count so too. The names of new files SHALL reach the model on one line each and without hidden characters.

#### Scenario: A file that asks for a message
- **WHEN** a new file starts a routine that may send by itself and refuses and continues, and it then wants to send
- **THEN** nothing is sent and its result says that it had read content from outside

#### Scenario: Started by hand
- **WHEN** the person starts that routine with "Run now" and its first step is to send something
- **THEN** it asks, or leaves the step out where nobody can answer

### Requirement: Text from outside keeps its mark in a project
When a chat gets a card, a notebook section, a search result or a transcript that comes from a chat that read content from outside, it SHALL count as having read content from outside, once for each version of that text, its title included. The same SHALL hold for text that the person takes from a chat, from search results or from a web page into a message with the app's own buttons. A file of the person's SHALL carry no mark. The titles of subscribed feeds SHALL NOT be in a tool's description.

#### Scenario: A card from a chat that read a page
- **WHEN** a chat allowed to work on this computer gets the card of a sibling that has read a web page since
- **THEN** its next command there asks once, and the following messages do not ask again for the same card

#### Scenario: Forwarded messages
- **WHEN** the person forwards messages of a chat that read a web page to a new chat
- **THEN** the new chat counts as having read content from outside

#### Scenario: A page added from the side panel
- **WHEN** the person adds a whole web page to the next message
- **THEN** that chat counts as having read content from outside

#### Scenario: A branch
- **WHEN** the person branches a chat that read a web page
- **THEN** the branch counts as having read it, and what was allowed in the first chat is not allowed in the branch

#### Scenario: A sibling that read nothing
- **WHEN** the sibling read only the person's files
- **THEN** its card adds no question
