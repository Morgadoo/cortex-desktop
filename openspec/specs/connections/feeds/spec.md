# connections/feeds Specification

## Purpose

How a person subscribes to RSS and Atom feeds and how the assistant reads them, as untrusted web content limited to subscribed addresses.

## Requirements

### Requirement: Feed subscriptions are set up in Ligações

The app SHALL keep a list of feed subscriptions (address and title) that the person adds, removes, imports from OPML and exports to OPML in Ligações → Web search. Adding a feed SHALL fetch its address once to check that it is an RSS or Atom feed and to read its title. Importing OPML SHALL add every `outline` with an `xmlUrl` and make no network request. Exporting SHALL write an OPML 2.0 document with one `outline` per subscription.

#### Scenario: Adding a feed

- **WHEN** the person adds `https://github.com/owner/project/releases.atom`
- **THEN** the feed appears in the list with the title the feed gives

#### Scenario: Adding something that is not a feed

- **WHEN** the person adds the address of an ordinary web page
- **THEN** the app says it is not an RSS or Atom feed and the list does not change

#### Scenario: OPML round trip

- **WHEN** the person imports an OPML file with three feeds, one nested in a folder, and then exports
- **THEN** the list has the three feeds and the exported OPML has an outline for each

### Requirement: The assistant reads subscribed feeds with feeds_read

When at least one subscription exists, the chat SHALL offer the tool `feeds_read` with the actions `list`, `read` and `mark_read`. `read` SHALL return the newest items of one subscribed feed or of every subscribed feed, each with an id, title, link, date when the feed gives one, a plain-text summary and whether it was marked read. The tool SHALL fetch only addresses on the subscription list and SHALL refuse a feed that is not on it. With no subscription the tool SHALL NOT be offered.

#### Scenario: Summarising the latest items

- **WHEN** the person is subscribed to a releases feed and asks the chat to summarise its latest items
- **THEN** the assistant calls `feeds_read` with `read` and answers from the items it returned

#### Scenario: A feed that is not subscribed

- **WHEN** the model calls `read` with an address that is not on the list
- **THEN** the tool fetches nothing and answers that the feed is not subscribed

#### Scenario: Marking read

- **WHEN** the model calls `mark_read` with two item ids and then `read` with `unread` set
- **THEN** those two items are not returned

### Requirement: Feed content is untrusted

What `feeds_read` returns SHALL go through the tool registry's untrusted-content path, as a web page fetched by the browser connector does: smuggled hidden characters SHALL be removed, and the conversation SHALL be marked as having read web content. From then on a tool that changes files SHALL ask first, and once private data has been read too, a tool that sends data SHALL ask first and a scheduled run SHALL refuse it. `feeds_read` itself SHALL count as a tool that sends nothing.

#### Scenario: Hidden instructions in an item

- **WHEN** an item's summary hides text in Unicode tag characters
- **THEN** the tool result does not contain those characters

#### Scenario: Changing files after reading

- **WHEN** a chat has read a feed and the model then calls a tool that writes a file
- **THEN** the app asks the person before that call runs

#### Scenario: A scheduled run that read a feed and mail

- **WHEN** a scheduled run has read a feed and an email and the model then calls a tool that sends data
- **THEN** the call is refused

### Requirement: No feed request without a reason

The app SHALL NOT fetch a feed at startup or in the background for subscriptions. A subscribed feed SHALL be fetched only when the person adds it, when `feeds_read` reads it, or when a task triggered by new feed items checks it.

#### Scenario: Starting the app

- **WHEN** the app starts with five subscriptions
- **THEN** it makes no request to any of them

### Requirement: Marking items read as they are read is an option

By default, items SHALL be marked read only when `mark_read` is called. An advanced option, "Mark items read once the assistant has read them", SHALL mark every item that `read` returns as read.

#### Scenario: Default

- **WHEN** the option is off and `read` returns five items
- **THEN** none of them is marked read

#### Scenario: Option on

- **WHEN** the option is on and `read` returns five items
- **THEN** a second `read` with `unread` set returns none of them
