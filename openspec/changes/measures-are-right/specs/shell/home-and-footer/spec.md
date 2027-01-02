## MODIFIED Requirements

### Requirement: The footer shows the user's name and the month's spend
The sidebar footer SHALL show the user's name ("You" when none is set) and, under it, what was spent this month, from the same measure as the page "Performance", as "$X.XX this month" in English and in the language's own form in the others. It SHALL leave the spend line out when that sum is zero or unknown, and SHALL NOT show a provider's or a model group's name.

#### Scenario: Fresh profile
- **WHEN** a new profile with no chats opens the app
- **THEN** the footer shows the name and no spend line, and no "Agent programs" or "Profiles"

#### Scenario: Spend this month
- **WHEN** the requests of this month cost $0.42 in all
- **THEN** the footer shows "$0.42 this month" under the name, and "0,42 $ este mês" in Portuguese

#### Scenario: Only last month
- **WHEN** every request with a cost was made in an earlier month
- **THEN** the footer shows no spend line
