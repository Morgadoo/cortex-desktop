## ADDED Requirements

### Requirement: A page says where the time went
The page "Performance" SHALL show, for the last 7 or 30 days, where the time went, the tools with their uses, usual time, slowest time, failures and calls that did not run, the models with their replies, tokens, cache, cost and time until they began, and what failed. It SHALL use plain words, and SHALL show stored names, sizes and the 95th percentile only with advanced options.

#### Scenario: Thirty days
- **WHEN** the person chooses 30 days
- **THEN** every part of the page is about the last 30 days

#### Scenario: Something is not known
- **WHEN** some replies have no known price
- **THEN** the page says how many, and does not show them as free

### Requirement: One request opens step by step
The page SHALL list the requests of the period and open one into its steps in order, with how long each ran and how long it waited for the person. The title of a chat SHALL come from the chat, and a confidential or deleted chat SHALL NOT be named.

#### Scenario: A request with a card
- **WHEN** the person opens a request in which a command waited for approval
- **THEN** the step shows the time it ran and the time it waited for the person apart

#### Scenario: The chat was deleted
- **WHEN** the request's chat is gone
- **THEN** the page says "A deleted chat" and still shows the steps

### Requirement: The app says one cost for the month
The page, the sidebar, Settings and the agents' pages SHALL take what was spent this month from the same measure, for the month of the person's own time zone. There SHALL be no second place with another sum. The page SHALL say that it counts what ran on this computer, and in the month of the update from which day on everything is measured.

#### Scenario: A chat from last month goes on
- **WHEN** a chat spent $2 last month and $1 this month
- **THEN** every place counts $1 of it this month

#### Scenario: A chat that came from another device
- **WHEN** a chat that another device paid for arrives by sync
- **THEN** it adds nothing to the month here

#### Scenario: The last evening of a month
- **WHEN** a request is made at 23:30 on the last day of the month by the person's clock
- **THEN** it counts in that month everywhere

### Requirement: The page is clear in every state
The page SHALL have states for loading, for nothing measured yet and for numbers that cannot be read, with a way to try again. It SHALL work by keyboard, in both themes, in a narrow window, in Arabic and in the six languages, and SHALL NOT tell parts apart by colour alone. It SHALL say what it does not measure.

#### Scenario: A new profile
- **WHEN** the person opens the page before the first request
- **THEN** it says that times show after a message is sent

#### Scenario: The file cannot be read
- **WHEN** the statistics cannot be opened
- **THEN** the page says so and offers "Try again", and does not show zeros
