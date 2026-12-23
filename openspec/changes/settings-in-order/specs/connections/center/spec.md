## ADDED Requirements

### Requirement: A connection not set up yet is one row
Calendars and contacts, Telegram, Slack and Discord SHALL each be one row with an icon, a name, one sentence and "Set up", like the apps, and SHALL open their form only when the person asks. A connection already set up SHALL keep the same place, SHALL say in its row what it is connected to, and SHALL offer its settings.

#### Scenario: Opening Messengers for the first time
- **WHEN** the user opens Messengers with nothing set up
- **THEN** there are three rows with "Set up", and no token field

#### Scenario: Telegram already connected
- **WHEN** a Telegram bot is connected
- **THEN** its row is still the first, names the bot, and opens on the same controls as before

#### Scenario: Setting one up
- **WHEN** the user presses "Set up" on Calendars and contacts and adds one
- **THEN** the form stays open with the calendar listed, and the row says how many there are
