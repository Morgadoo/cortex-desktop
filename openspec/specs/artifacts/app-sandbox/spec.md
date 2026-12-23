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

### Requirement: Mini apps may ask Rápido for text through the host bridge
A mini app that declares the `model` capability SHALL be able to ask for text by sending a JSON-RPC `sampling/createMessage` message to its host page with `postMessage`; the host SHALL answer only messages from a frame it made for that app, SHALL answer with the Rápido profile only, without tools and without a backup model, and SHALL refuse an app that did not declare `model`. The iframe's `sandbox` attribute and the app's content security policy SHALL stay as they are.

#### Scenario: Undeclared
- **WHEN** an app without the `model` capability sends `sampling/createMessage`
- **THEN** it gets an error and the person is not asked

#### Scenario: Rápido only
- **WHEN** an approved app asks for text
- **THEN** the request goes to the model of the Rápido profile, whatever model the chat uses

#### Scenario: The sandbox is unchanged
- **WHEN** an app with the `model` capability runs
- **THEN** its frame has the same `sandbox` attribute and the same `connect-src 'none'` policy as any app

### Requirement: The person approves the model capability once per version
The first time an app version asks for text, the app SHALL ask the person to allow it; no request SHALL be made before the person allows it, the grant SHALL be recorded for that version only, and a new version SHALL ask again.

#### Scenario: Denied without approval
- **WHEN** an app that declares `model` asks for text and the person has not allowed it
- **THEN** no model is called until the person allows it, and refusing returns an error to the app

#### Scenario: A new version
- **WHEN** an allowed app is changed into a new version and asks for text
- **THEN** the person is asked again

### Requirement: The app's classification applies to its model calls
An app's model calls SHALL follow its own classification: a confidential or restricted app SHALL be answered only by a model on this computer, or get an error when there is none. An app that also asks for a Ligação SHALL be refused the model unless the advanced setting "Apps may use the model and Ligações together" is on; the setting SHALL be off by default and SHALL warn before it is turned on, and with it on the app's classification SHALL still decide which model answers.

#### Scenario: A confidential app
- **WHEN** a confidential app asks for text and Rápido is a cloud model
- **THEN** a model on this computer answers, or the app gets an error and nothing leaves the computer

#### Scenario: Model and a Ligação
- **WHEN** an app declares both `model` and a `connection:` capability and the advanced setting is off
- **THEN** its model calls are refused with a message that this needs the advanced setting

#### Scenario: Model and a Ligação with the setting on
- **WHEN** the advanced setting is on and an approved app that declares both asks for text
- **THEN** the model answers, under the app's classification

#### Scenario: Turning the setting on
- **WHEN** the person turns the setting on
- **THEN** the app first warns that text from a Ligação can carry instructions, and the setting changes only if the person confirms

### Requirement: The bridge answers only frames it made
The host bridge SHALL answer a message only when it comes from the window of a frame the app made for a mini app or a server's view and still shows, and when its origin is the opaque origin of a sandboxed frame; it SHALL know which app or server speaks from that frame, never from the message, and SHALL reply to that window only.

#### Scenario: Another window
- **WHEN** a message in the bridge's shape comes from a window the bridge did not register
- **THEN** it is ignored and nothing is called

#### Scenario: A frame with a real origin
- **WHEN** a registered frame's message arrives with an origin other than `null`
- **THEN** it is ignored

#### Scenario: A frame taken off the page
- **WHEN** a frame was removed and its window still sends a message
- **THEN** it is ignored

### Requirement: Mini apps may use the Ligações they declared
A mini app that declares `connection:<server>` for an MCP server SHALL be able to call that server's tools with JSON-RPC `tools/call` through the host bridge. The host SHALL refuse a Ligação the app did not declare without asking, SHALL ask the person before the first call of each Ligação for the app's current version, and SHALL ask again for a new version. The iframe's `sandbox` attribute and the app's content security policy SHALL stay as they are.

#### Scenario: Undeclared Ligação
- **WHEN** an app that declared `connection:news` calls a tool of `calendar`
- **THEN** it gets an error, the person is not asked and no server is called

#### Scenario: Not yet allowed
- **WHEN** an app calls a declared Ligação the person has not allowed for this version
- **THEN** no tool runs until the person allows it, and refusing returns an error to the app

#### Scenario: A new version
- **WHEN** an allowed app is changed into a new version and calls the Ligação
- **THEN** the person is asked again

#### Scenario: Live data
- **WHEN** an allowed app reads a feed through its Ligação and the feed changes
- **THEN** the app shows the new items the next time it reads, without being rebuilt

### Requirement: An app's calls pass the model's gate
Every call a mini app makes to a Ligação SHALL pass the same approval rules, per-tool policy, untrusted-content gate and approval card as the model's calls, in the strictest approval mode, under the app's own scope. An app SHALL make at most 30 calls a minute and 300 an hour, with arguments of at most 16 KB. Every call of a confidential or restricted app SHALL ask the person.

#### Scenario: A call that changes something
- **WHEN** an allowed app calls a tool that is not read-only
- **THEN** the person sees an approval card for that call, as for the model's

#### Scenario: A confidential app
- **WHEN** a confidential app calls a read-only tool of an allowed Ligação
- **THEN** the person sees an approval card with the call's arguments before anything is sent

#### Scenario: A call loop
- **WHEN** an allowed app calls tools more than 30 times in a minute
- **THEN** the further calls are refused until the minute passes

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

### Requirement: An app can give the person a file
A download link with a `blob:` or `data:` address SHALL open the system's save dialog with the suggested name, and nothing SHALL be written unless the person confirms. MCP interfaces SHALL NOT have this.

#### Scenario: Export button
- **WHEN** the person clicks a button that makes the app click a download link
- **THEN** a save dialog opens, and confirming it writes the app's bytes

#### Scenario: Without a click
- **WHEN** an app starts a download by itself
- **THEN** no dialog opens

#### Scenario: A name that would run
- **WHEN** the suggested name is a program or launcher
- **THEN** the dialog suggests it with `.txt` added

### Requirement: A chat runs one app at a time
Of the app cards in a chat, only the newest SHALL run unless the person asks for another. Every other card SHALL show the app's title, its version and a button that runs it in place of the running one.

#### Scenario: A long chat is opened
- **WHEN** the person opens a chat with several versions of an app
- **THEN** at most the newest one is started

#### Scenario: An older version
- **WHEN** the person presses "Run this version" on an older card
- **THEN** that version runs and the other one stops

### Requirement: A redrawn reply keeps the running app
Drawing the conversation again SHALL NOT load the running app again.

#### Scenario: A reply ends or is stopped
- **WHEN** a reply ends or is stopped while an app runs in the chat
- **THEN** the app keeps what it held

### Requirement: No second copy behind another view
A card SHALL NOT start its app while the side panel, a dialog or the app's own window shows it.

#### Scenario: The side panel
- **WHEN** the person opens a not yet used app in the side panel
- **THEN** one copy of it runs

#### Scenario: A chat opened while the app is in its own window
- **WHEN** the person opens an app in a window of its own, leaves the chat and comes back
- **THEN** no copy starts in the chat, and "Run this version" brings the window forward

#### Scenario: The window is closed
- **WHEN** the person closes the app's own window while its card is on screen
- **THEN** the card runs the app with what the window saved

### Requirement: A version runs as it was saved
An app shown as version n, in a card or in the history, SHALL be that version's page and files, not the current one.

#### Scenario: An older version with several files
- **WHEN** the person runs version 1 of an app that has a version 2
- **THEN** its page and every file it links to are version 1's

#### Scenario: A version that does not exist
- **WHEN** a version the app does not have is asked for
- **THEN** nothing is served
