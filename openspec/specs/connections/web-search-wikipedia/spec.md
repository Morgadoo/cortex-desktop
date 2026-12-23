# connections/web-search-wikipedia Specification

## Purpose

Give a person without a search key encyclopedia facts when the keyless web search fails, without
letting them pass for a search of the web.

## Requirements

### Requirement: Wikipedia answers only when the keyless search failed
With the keyless engine chosen, the app SHALL ask Wikipedia only after both of its pages gave
nothing usable for the question. It SHALL NOT ask it with Private on, for a search limited to
sites that do not include Wikipedia, or when another engine is chosen.

#### Scenario: Both pages fail
- **WHEN** Bing and DuckDuckGo give nothing usable and Private is off
- **THEN** at most two requests, one at a time, go to Wikipedia

#### Scenario: Private
- **WHEN** Private is on
- **THEN** nothing is sent to Wikipedia

#### Scenario: Told to wait
- **WHEN** Wikipedia answers that the app should wait
- **THEN** the search gives up and nothing is asked before that time

### Requirement: Results from Wikipedia are marked
Results from Wikipedia SHALL be marked for the model and for the person. The model SHALL be told
that the web search failed and that they are not current news or prices. The reply SHALL show one
line saying only Wikipedia was used instead of the failed-search error, with the offer of a free
key only when Private is off.

#### Scenario: Wikipedia also fails
- **WHEN** Wikipedia gives nothing either
- **THEN** the reply shows that the web search did not work
