# settings/local-api Specification

## Purpose

What the local API server answers: other apps on this computer, with a key, and never a web page.

## Requirements

### Requirement: The local API server serves no web page

The local API server SHALL answer only requests that carry its key, and SHALL send no CORS headers, so a web page cannot call it. It SHALL NOT serve a website widget script or a widget chat endpoint, and Settings SHALL NOT offer a website widget.

#### Scenario: The widget script is gone

- **WHEN** the server is on and something requests `/widget.js`
- **THEN** the server answers 404

#### Scenario: A page's preflight

- **WHEN** a web page sends an `OPTIONS` request to `/widget/chat`
- **THEN** the answer carries no `Access-Control-Allow-Origin` header

#### Scenario: The settings card

- **WHEN** the user opens the local API card in Settings
- **THEN** it shows the switch, port, key and recent requests, and no "Website widget" section
