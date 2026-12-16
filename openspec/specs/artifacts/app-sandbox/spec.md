# artifacts/app-sandbox Specification

## Purpose

Defines what a mini app and a diagram or slide frame may load and reach from inside their sandbox, so that diagrams work without Internet and no app can send the user's data to a server on its own.

## Requirements

### Requirement: Diagrams and slides draw without Internet
Mermaid diagrams and Marp slides SHALL be drawn with libraries shipped inside the app, and drawing them SHALL make no network request.

#### Scenario: Diagram offline
- **WHEN** the computer has no network and an answer contains a Mermaid block
- **THEN** the diagram is drawn

#### Scenario: Slides offline
- **WHEN** the computer has no network and an answer contains a Marp deck
- **THEN** the slides are drawn

#### Scenario: Libraries loaded on demand
- **WHEN** the app starts and no diagram or deck is shown
- **THEN** neither library is loaded

### Requirement: The diagram frame has no network
The frame that draws diagrams and slides SHALL load scripts only from the app and SHALL be unable to open any network connection.

#### Scenario: A diagram tries to load a remote resource
- **WHEN** diagram code references a remote image or script
- **THEN** the request is blocked and no request leaves the computer

### Requirement: Mini apps cannot send data out
A mini app SHALL NOT be able to open network connections, load images or media from remote addresses, submit forms, frame other pages or open new windows, in the chat and in its own window alike.

#### Scenario: fetch to a remote server
- **WHEN** an app calls `fetch` or opens a WebSocket to a remote address
- **THEN** the request is blocked

#### Scenario: Remote image as a channel
- **WHEN** an app adds an image whose address is on a remote server
- **THEN** the image is not requested

#### Scenario: Opening a window
- **WHEN** an app calls `window.open` or follows a link with a new-window target to a remote address
- **THEN** no window opens and no request is made

#### Scenario: App in its own window
- **WHEN** the same app runs in its own window
- **THEN** the same restrictions apply

### Requirement: Published libraries still load
A mini app SHALL still be able to load scripts and styles from the content delivery hosts the model is told to use, until the app ships its own library set.

#### Scenario: App using a charting library
- **WHEN** an app loads a charting library from one of those hosts and the computer is online
- **THEN** the app runs and draws its chart

### Requirement: No Internet permission for apps yet
The app SHALL NOT offer a way to give a mini app network access, and SHALL tell the model that apps run without network access.

#### Scenario: Model writes an app that needs live data
- **WHEN** the model is asked for an app showing data
- **THEN** the tool's guidance tells it the app cannot fetch from the network and must contain its data

### Requirement: An app's snapshot runs nothing and loads nothing from outside
The app protocol SHALL serve a static snapshot of an app's page at `snapshot/<id>/` under a policy that allows no script and no network (styles, images and fonts only from the app itself or inline), with every script element removed and nothing cached, and SHALL refuse its JavaScript files there. The gallery SHALL show it in a frame sandboxed without scripts.

#### Scenario: The snapshot's policy
- **WHEN** the snapshot of an app is requested
- **THEN** it is served with `script-src 'none'` and `connect-src 'none'`, `Cache-Control: no-store`, and its HTML contains no `<script>`

#### Scenario: A script file
- **WHEN** `snapshot/<id>/app.js` of a multi-file app is requested
- **THEN** the answer is "not found"
