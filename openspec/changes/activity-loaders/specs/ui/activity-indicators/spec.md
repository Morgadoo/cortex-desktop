## ADDED Requirements

### Requirement: One loader per kind of wait
The interface SHALL show each wait with the loader its state maps to in one vocabulary (`ui/activity.ts`). A loader SHALL be decorative, beside words that say what happens, and SHALL keep a fixed, contained box so it never moves the layout.

#### Scenario: Before the first token
- **WHEN** a message was sent and nothing of the reply has arrived
- **THEN** the status line shows the Sigma mark and "Thinking…" with a shimmer, and the live answer has `aria-busy="true"`

#### Scenario: A tool runs
- **WHEN** a step of the reply runs a tool
- **THEN** its row shows the orbit where its icon goes, and its title shimmers until it ends

#### Scenario: A machine starts
- **WHEN** an agent's machine is being built or started
- **THEN** its badge shows the halo beside "Building"

#### Scenario: Tasks at work in the sidebar
- **WHEN** a chat answers or a code task works while another chat is open
- **THEN** its sidebar row shows the dot pulse, inside the "Working" badge for a code task

### Requirement: Long waits show their time
A status line that waits SHALL add the elapsed time only after 10 seconds ("· 12s"), and the count SHALL tick on its own without redrawing the line.

#### Scenario: A slow first token
- **WHEN** the first token takes 14 seconds
- **THEN** the line shows no time for the first 10 seconds, then "· 10s" counting up each second

### Requirement: The Indicator style setting
Appearance SHALL offer, at the advanced level, "Indicator style" with Automático (the default, one loader per state) and each loader kind; a kind chosen SHALL show for every state, at each place's own size. Each choice SHALL show its loader moving.

#### Scenario: One kind everywhere
- **WHEN** the person chooses Orbit
- **THEN** the status line, the sidebar's running chats and the running steps all show the orbit

### Requirement: Loaders keep a still state
With Animations reduced, every loader SHALL show a still pose that reads as working and breathe only on opacity; with Animations off it SHALL show the still pose and no motion. The Sigma mark SHALL show the static logo in both. Loaders SHALL animate only `transform`, `opacity` and, for the Sigma rings, `stroke-dashoffset`.

#### Scenario: Reduced
- **WHEN** Animations is Reduzidas and the reply is thinking
- **THEN** the dot grid shows a still checker that fades in and out slowly, and nothing moves

#### Scenario: Off
- **WHEN** Animations is Desligadas
- **THEN** the loaders show their still pose without any animation, beside their words

### Requirement: The Sigma mark
The Sigma loader SHALL draw the novo3d logo tilted −30°: a core ring with a soft core and glow, a dashed ring through the logo's gradient whose dashes run along the ellipse, a dotted outer ring drifting the other way, and two dots orbiting the outer ellipse while staying round, on slow loops of 9 to 14 seconds; at 24 px or less only the ring and the two dots. It SHALL follow the dark export in the dark theme and the transparent export in the light theme.

#### Scenario: Startup
- **WHEN** the app takes more than 250 ms to load its chats and models
- **THEN** the large Sigma mark shows on the page colour, and leaves when the app is ready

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
