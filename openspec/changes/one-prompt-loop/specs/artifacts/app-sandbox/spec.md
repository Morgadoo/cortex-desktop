## ADDED Requirements

### Requirement: A module import of three.js uses the built-in copy
When an app's page is served, a module of the page that imports three.js SHALL use the bundled copy, because a sandboxed app cannot fetch a module. The app's stored source SHALL stay as the model wrote it.

#### Scenario: App that imports a 3D library as a module
- **WHEN** an app's page maps `three` to a CDN address and imports it in a module
- **THEN** the page is served with the bundled script, the import uses it, and the scene is drawn without a network

#### Scenario: App that imports an add-on
- **WHEN** the page also imports one of the library's add-ons, which are not built in
- **THEN** the app's card says that part of it needs the internet

## MODIFIED Requirements

### Requirement: Mini apps load only libraries built into the app
A mini app SHALL load scripts, styles and fonts only from its own files, inline code and the libraries the app ships (Chart.js, D3 and three.js, under `/_vendor/`); its policy SHALL name no remote host. The model SHALL be told to use those libraries and a system font stack. When an app's page is served, a CDN address of a built-in library of the same major version SHALL be replaced by the bundled copy.

#### Scenario: App using the built-in charting library offline
- **WHEN** the computer has no network and an app loads `/_vendor/chart.js` and draws a chart
- **THEN** the chart is drawn and no request leaves the computer

#### Scenario: App written for a CDN
- **WHEN** an app's page loads Chart.js 4 from `cdn.jsdelivr.net`
- **THEN** the page is served with the bundled copy's address instead

#### Scenario: A remote script or font
- **WHEN** an app loads a script from a CDN that is not a built-in library, or a web font from Google Fonts
- **THEN** the request is refused by the app's policy
