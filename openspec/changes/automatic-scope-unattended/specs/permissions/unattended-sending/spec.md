## Purpose

What a routine or a messenger may send, and do on websites, when nobody is there to answer.

## ADDED Requirements

### Requirement: Sending with nobody there has a switch of its own
Each routine and each messenger SHALL have a switch, "Send messages and act on websites", off by default and separate from "Allow changes". With it off, a run that wants to send something or act on a website SHALL ask where it may pause and SHALL be refused elsewhere. Only the person SHALL be able to turn it on, in the routine or in Connections.

#### Scenario: Only "Allow changes" is on
- **WHEN** a routine with "Allow changes" that is set to refuse and continue edits a file and then sends a message
- **THEN** the file is changed, the destination receives nothing, and the run's result says that it did not send and which switch allows it

#### Scenario: Off, in a routine that pauses
- **WHEN** a routine set to pause wants to send a message
- **THEN** it waits with a card, and the message goes only with a yes

#### Scenario: Only the new switch is on
- **WHEN** a routine without "Allow changes" and with this switch on sends a message and then writes a file
- **THEN** the message is sent without a card, and the file is asked about or left out

#### Scenario: The assistant creates a routine
- **WHEN** a model schedules a routine whose instructions say to send messages, or an agent is imported with one
- **THEN** the switch is off, and nothing the model can call turns it on

#### Scenario: A worker
- **WHEN** a routine with the switch on gives part of its work to a worker, and the worker sends a message
- **THEN** it is sent as if the routine had sent it

#### Scenario: Turned off during a run
- **WHEN** the person turns the switch off while a run is working
- **THEN** the run's next message is asked about or left out

### Requirement: The switch covers sending and websites only
With the switch on, a run SHALL send messages and web requests, and act on websites, without a card. Publishing work, paying, deleting, changing a connected service and using a tool whose effect is unknown SHALL still ask, or be refused where nobody can answer.

#### Scenario: A push
- **WHEN** a routine with both switches on that is set to refuse and continue runs `git push`
- **THEN** nothing is pushed, and its result says so

#### Scenario: A connected service
- **WHEN** that routine calls a tool that pays, or one that changes something in a connected service
- **THEN** the call is refused and the service receives nothing

### Requirement: A run stops before a payment on a website
Before a click or Enter that a run makes under this switch, the app SHALL look at the page itself. When the element's label says that it pays or orders, or its form has a payment card field, the run SHALL stop there, and its result SHALL say that the person has to do that step. What the model says about the step SHALL NOT decide.

#### Scenario: A button that pays
- **WHEN** a run fills in an order and clicks a button whose label is "Pay now", in any language of the app
- **THEN** the button is not pressed, the shop receives no order, and the run's result says that it stopped before a payment

#### Scenario: A form with a card field
- **WHEN** the button says "Continue" and its form has a field for a card number
- **THEN** the button is not pressed

#### Scenario: An ordinary form
- **WHEN** a run fills in a contact form and presses "Send"
- **THEN** the form is sent

### Requirement: Content from outside comes before the switch
After a run reads content from outside, its next message or web request that sends SHALL ask once more, whatever the switch says, with a card that says why. A yes SHALL cover what was read until then, unless the chat also read private data: then each message SHALL ask. Where nobody can answer, the step SHALL be left out and the result SHALL say so.

#### Scenario: Mail, then a message
- **WHEN** a routine with the switch on that is set to refuse and continue reads mail and then wants to send a message
- **THEN** nothing is sent, and its result says that it had read content from outside

#### Scenario: In a routine that pauses
- **WHEN** the same routine pauses instead
- **THEN** one card asks and says why, and after a yes its next messages go without another until it reads from outside again

#### Scenario: It also read private data
- **WHEN** that routine has read private data as well as content from outside, and wants to send two messages
- **THEN** each message has its own card, as in any chat, and a yes to the first says nothing about the second

#### Scenario: From its own folder
- **WHEN** a routine with both switches on runs a script of its folder and sends what the script printed
- **THEN** it is sent without a card

### Requirement: What a website itself shows does not stop work on it
After a run with the switch on reads content from outside, its next step on a website or on an agent's machine SHALL ask once more, or be left out where nobody can answer. What that same website or machine shows SHALL NOT count for this.

#### Scenario: One website
- **WHEN** a routine with the switch on opens a website, reads its pages and fills in a form there
- **THEN** no card appears and nothing is left out

#### Scenario: Two websites
- **WHEN** it reads one website and then acts on another
- **THEN** the step on the second asks, or is left out

### Requirement: What starts a run can be content from outside
The new items that start a feed routine, and the input with which a program starts a run through the local API, SHALL count as content from outside that the run has read.

#### Scenario: Started by a feed
- **WHEN** new items of a feed start a routine with the switch on, and its first step is to send their titles
- **THEN** it asks, or leaves the step out

#### Scenario: Started through the local API
- **WHEN** a program starts a routine with the switch on and gives it an input, and its first step is to send something
- **THEN** it asks, or leaves the step out; started without an input, it sends

### Requirement: A routine that used to send asks before it goes quiet
A routine with "Allow changes" that sent something or acted on a website by itself before this switch existed SHALL ask its person whether it still may: in one notification when the app starts, in its row and in "Needs you". Until there is an answer, a run that reaches such a step SHALL wait there with a card, also when it is set to refuse and continue. Saving the routine SHALL be the answer.

#### Scenario: After the update
- **WHEN** the app starts for the first time with this change, and a routine with "Allow changes" sent an email last week without a card
- **THEN** one notification names it, its row says that it used to send by itself and offers "Choose", and the switch is off

#### Scenario: The run comes first
- **WHEN** that routine, set to refuse and continue, runs before the person answers
- **THEN** it waits at the email with a card, and the email goes if the person allows it in time

#### Scenario: The answer
- **WHEN** the person opens the routine and saves it with the switch off
- **THEN** its row and "Needs you" no longer ask, and its next run leaves the email out and says so

#### Scenario: A routine that never sent
- **WHEN** a routine with "Allow changes" only wrote files until now
- **THEN** nothing asks about it, and its editor shows one more switch, off

#### Scenario: The log cannot tell
- **WHEN** the activity log was cleared after that routine last ran
- **THEN** the routine is asked about

### Requirement: A messenger says what it did not do
When a turn started from a messenger leaves out a step because nobody could approve it there, the app SHALL add to the reply, in its own words and language, what was not done and what the person can do.

#### Scenario: Not allowed to send
- **WHEN** a paired person asks from Telegram to email somebody, and the messenger's switch is off
- **THEN** no email is sent, and the reply says so and names the switch and where it is, whatever the model wrote

#### Scenario: After a web page
- **WHEN** the switch is on, that chat has read a web page, and nobody can be asked from that messenger
- **THEN** no email is sent, and the reply says why and that `/new` starts a chat that has read nothing
