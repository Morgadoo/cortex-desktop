## ADDED Requirements

### Requirement: The time of a tool is the time it ran
For each tool call Cortex SHALL record apart how long it ran and how long it waited for the person. Approval cards, questions, sites, a machine that the person holds and the cards of other agents that the call set to work SHALL count as waiting. The checks before a call SHALL NOT count as running.

#### Scenario: A card waits for ten minutes
- **WHEN** a command that takes 1 second is approved after 10 minutes
- **THEN** it ran for about 1 second and waited for about 10 minutes

#### Scenario: A worker asks
- **WHEN** a worker's card waits for 5 minutes during a `delegate` call
- **THEN** neither the worker's call nor the `delegate` call counts those minutes as running

### Requirement: No moment counts twice in a total
The time of a request SHALL be split into the model, tools, waiting for the person, waiting for the model's service and the rest, which SHALL add up to the time it took. Calls made at once, tools that call tools and the work of other agents SHALL count once in the total of a request and of a period.

#### Scenario: Three calls at once
- **WHEN** a request makes three calls at the same time and each runs for 10 seconds
- **THEN** each call has 10 seconds and the request has about 10 seconds of tools

#### Scenario: Another agent works
- **WHEN** a request sets a worker to work for a minute
- **THEN** the period has that minute once and the worker's tokens once

### Requirement: Each attempt of a model is recorded by itself
Cortex SHALL record each attempt with its own time, the wait before it, the time to its first piece and the tokens read from and written to the cache, as far as the service says them. An attempt that the person stopped SHALL be recorded as stopped, and one that Cortex gave up on after a time as failed.

#### Scenario: The service is busy twice
- **WHEN** two attempts fail and the third answers
- **THEN** there are three records, and the waits between them are in none of their times

#### Scenario: A summary takes too long
- **WHEN** Cortex gives up on a summary after its time limit
- **THEN** the attempt is a failure of the kind "timeout", and not a stop

### Requirement: What is not known is said to be not known
A value that Cortex does not know SHALL be stored and shown as not known, never as zero. A median or an average SHALL be made only of the calls whose value is known.

#### Scenario: A service does not report its cache
- **WHEN** a service says nothing of cached tokens
- **THEN** the record has no value for them

#### Scenario: Calls from before this version
- **WHEN** a period has calls recorded by an earlier version
- **THEN** they count as uses, and their whole time is not taken for the time they ran

### Requirement: A stopped call is not a failure of the tool
Cortex SHALL record a call that was stopped as stopped. A call that the person declined, a rule refused or a stop reached before it ran SHALL be recorded as not run. None of these SHALL count as a failure of the tool, nor against a written tool. The statistics SHALL say how many calls of a tool did not run.

#### Scenario: The person stops a reply
- **WHEN** a command runs and the person presses Stop
- **THEN** the call is recorded as stopped, with the time it ran, and the tool has no failure more

#### Scenario: A tool is always refused
- **WHEN** a rule refuses every call of a tool
- **THEN** the statistics show its calls as not run, and no failure

### Requirement: Every cost is measured
Cortex SHALL record here every cost that a chat counts: replies, replies that broke off, summaries, questions beside the chat and the work of other agents. Known costs and estimates SHALL stay apart. A request answered by an external program SHALL be recorded with its whole time and what the program reported, and with the rest as not known.

#### Scenario: A chat with everything
- **WHEN** a chat has a reply that broke off, a summary, a question beside the chat and a worker
- **THEN** the known cost and the estimate of the chat are the same as those of its requests here

#### Scenario: A program reports its cost
- **WHEN** an external coding agent answers and reports $0.25
- **THEN** the month has $0.25 more, and the request shows no split of its time

#### Scenario: A program reports nothing
- **WHEN** it reports neither money nor tokens
- **THEN** both are not known, and not zero

#### Scenario: A program is stopped
- **WHEN** the person stops a program that had said what it used
- **THEN** that counts once, and a program that had said nothing has tokens and cost as not known

### Requirement: The assistant reads the usual and the slow
The usage statistics SHALL give the median and the 95th percentile of each tool beside its average, and the 95th only with enough calls. They SHALL name the most used tools and say how many more there are.

#### Scenario: One slow call
- **WHEN** one of 100 calls takes 10 minutes and the others 1 second
- **THEN** the median is 1 second

### Requirement: Detail stays 35 days and totals one year
Cortex SHALL keep each call for 35 days, then totals by day, tool and model for 366 days, with a limit on the names of a day. Monthly budgets, the lifecycle of written tools and statistics of up to 365 days SHALL stay right across that change. This work SHALL NOT run during a reply.

#### Scenario: The last day of a month of 31 days
- **WHEN** an agent with a monthly budget is checked on the 31st
- **THEN** what it spent on the 1st counts

#### Scenario: A day becomes totals
- **WHEN** Cortex closes while a day is made into totals
- **THEN** after the next start that day counts once

### Requirement: The statistics lead to no chat that is gone
When a chat is deleted for good, or a temporary chat is gone, its id SHALL leave the statistics, with what names its memories and pages. What was only offered to a request SHALL leave after 7 days. Its times, tokens and cost SHALL stay. Names of connections' tools SHALL leave every table, for the records of temporary and confidential chats when the request ends, and all records when the connection is removed.

#### Scenario: A chat is deleted for good
- **WHEN** the person deletes a chat from Recently deleted
- **THEN** its id is in no file of the statistics, and the month's cost is the same

#### Scenario: A chat in Recently deleted
- **WHEN** the person puts a deleted chat back
- **THEN** its requests still lead to it

### Requirement: The statistics hold no content
The statistics SHALL hold no message, argument, command, path, file name, address, search words or text of an error. The words that the person gives with a rating SHALL stay only in the chat. An error SHALL be one of a closed list of kinds. Nothing of the statistics SHALL leave the computer.

#### Scenario: A tool fails with a path in its error
- **WHEN** a tool answers with an error that names a file
- **THEN** the statistics have only the kind of error, or none

#### Scenario: A rating with words
- **WHEN** the person says why an answer was bad
- **THEN** the words are in the chat and in no file of the statistics

#### Scenario: Old words that no chat holds
- **WHEN** an earlier version left words here that are not in the chat, and the person did not remove that answer
- **THEN** they are not deleted

### Requirement: Statistics never stop or slow a reply
Recording a call SHALL NOT wait for the disk, and a failure to record SHALL NOT end or change a reply. The cost for each call on a real disk and the preparation of a turn SHALL be measured before and after, and written in `docs/performance.md`.

#### Scenario: The disk is full
- **WHEN** a call cannot be recorded
- **THEN** the reply goes on as if it had been

### Requirement: An earlier version does not damage the statistics
A Cortex from before this change SHALL be able to read and write the same file, and this one SHALL read what it wrote, with what it did not record as not known.

#### Scenario: Back and forth
- **WHEN** this version, an earlier one and this one again record calls in the same folder
- **THEN** every call is there, and nothing recorded by this version was changed
