## REMOVED Requirements

### Requirement: Published libraries still load
**Reason**: Loading scripts, styles and fonts from content delivery hosts is a network call the person never configured, and apps broke offline (audit C4).
**Migration**: The app ships Chart.js and D3 and serves them at `/_vendor/`; a CDN address of either in an app's page is served as the bundled copy. See "Mini apps load only libraries built into the app".

## ADDED Requirements

### Requirement: Mini apps load only libraries built into the app
A mini app SHALL load scripts, styles and fonts only from its own files, inline code and the libraries the app ships (Chart.js and D3, at `/_vendor/chart.js` and `/_vendor/d3.js`); its policy SHALL name no remote host. The model SHALL be told to use those libraries and a system font stack. When an app's page is served, a CDN address of a built-in library of the same major version SHALL be replaced by the bundled copy.

#### Scenario: App using the built-in charting library offline
- **WHEN** the computer has no network and an app loads `/_vendor/chart.js` and draws a chart
- **THEN** the chart is drawn and no request leaves the computer

#### Scenario: App written for a CDN
- **WHEN** an app's page loads Chart.js 4 from `cdn.jsdelivr.net`
- **THEN** the page is served with the bundled copy's address instead

#### Scenario: A remote script or font
- **WHEN** an app loads a script from a CDN that is not a built-in library, or a web font from Google Fonts
- **THEN** the request is refused by the app's policy
