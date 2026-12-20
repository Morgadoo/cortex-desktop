# ui/activity-indicators Specification

## Purpose

Show what the app is waiting for and how long it has been waiting, including when animations are off.

## Requirements

### Requirement: One loader per kind of wait
The interface SHALL show each wait with the chosen loading animation, at the size of its place (`ui/activity.ts`); speech being heard or made SHALL show signal bars instead. Every loader SHALL draw in the text colour (`currentColor`), so it follows the theme and accent. A loader SHALL be decorative, beside words that say what happens, and SHALL keep a fixed, contained box so it never moves the layout.

#### Scenario: Before the first token
- **WHEN** a message was sent and nothing of the reply has arrived
- **THEN** the status line shows Deriva at 20 px and "Thinking…" with a shimmer, and the live answer has `aria-busy="true"`

#### Scenario: A tool runs
- **WHEN** a step of the reply runs a tool
- **THEN** its row shows the loading animation where its icon goes, and its title shimmers until it ends

#### Scenario: A machine starts
- **WHEN** an agent's machine is being built or started
- **THEN** its badge shows the loading animation beside "Building"

#### Scenario: Tasks at work in the sidebar
- **WHEN** a chat answers or a code task works while another chat is open
- **THEN** its sidebar row shows the loading animation in the accent, inside the "Working" badge for a code task

### Requirement: Long waits show their time
A status line that waits SHALL add the elapsed time only after 10 seconds ("· 12s"), and the count SHALL tick on its own without redrawing the line.

#### Scenario: A slow first token
- **WHEN** the first token takes 14 seconds
- **THEN** the line shows no time for the first 10 seconds, then "· 10s" counting up each second

### Requirement: The Loading animation setting
Appearance SHALL offer, without the advanced switch, "Loading animation" with Deriva (the default), Órbita, Sincronia, Matriz and Sigma; the one chosen SHALL show for every wait but speech, at each place's own size. Each choice SHALL show its animation moving.

#### Scenario: The default
- **WHEN** the person has never chosen
- **THEN** every wait shows Deriva: dots that leave a grid, form the mark's orbit, turn once and settle back

#### Scenario: Another animation
- **WHEN** the person chooses Sincronia
- **THEN** the status line, the sidebar's running chats and the running steps all show three bodies turning at constant speed

### Requirement: Loaders keep a still state
With Animations reduced, every loader SHALL show one still frame that reads as working and breathe only on opacity; with Animations off it SHALL show the still frame and no motion. The loops SHALL run only while a loader is on screen and the window is visible, and SHALL change nothing that lays the page out.

#### Scenario: Reduced
- **WHEN** Animations is Reduzidas and the reply is thinking
- **THEN** Deriva shows its dots still on the orbit, fading in and out slowly, and nothing moves

#### Scenario: Off
- **WHEN** Animations is Desligadas
- **THEN** the loaders show their still pose without any animation, beside their words

### Requirement: The startup splash
While the app loads its chats and models for more than 250 ms, it SHALL show the loading animation large, in the accent, on the page colour.

#### Scenario: Startup
- **WHEN** the app takes more than 250 ms to load its chats and models
- **THEN** the large loading animation shows on the page colour, and leaves when the app is ready

### Requirement: Content placeholders
Lists and galleries that load SHALL show grey skeleton shapes, faded in only after 300 ms, announced once as "Loading…", and a thumbnail SHALL show a grey placeholder until its picture loads or fails.

#### Scenario: The gallery loads slowly
- **WHEN** the artifact gallery has not loaded after 300 ms
- **THEN** card-shaped skeletons show where the cards will be

### Requirement: Copy and Send feedback
A copy button SHALL turn its icon into a check (with "Copied" on a worded button and as its accessible name) for 1.5 seconds and then return. The composer's action button SHALL turn its icon in when it changes between Send, Stop and Dictate, and only then.

#### Scenario: Copying an answer
- **WHEN** the person clicks Copy under an answer
- **THEN** the icon turns into a check named "Copied" and is back to Copy 1.5 seconds later, with no toast
