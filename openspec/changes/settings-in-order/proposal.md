## Why

R8.49, sixth round, second part. Settings and Connections were used in Portuguese, in simple mode, as someone new to the app. What got in the way:

- **Local models are offered twice, and the two lists disagree.** "This computer can run" says Gemma 4 12B "should run" and takes 7.3 GB. Two cards below, "Built-in models" says the same model is "slow, 6 tokens/s" and takes 7.1 GB. Two different functions judge it, with different limits for memory. Each list has its own Download.
- **Voice is at the bottom of Model**, almost four screens down. Decision B8 put it there when the simple list had few entries. The language for dictation asks for "a code like en, pt".
- **"Chat" has one switch.** What else is about chats sits in Profile, Privacy and Appearance.
- **Connections starts with a card for programmers.** Podman and Docker come before calendars. Telegram, Slack and Discord show three open forms asking for tokens. Email opens on "Other server", with IMAP and SMTP.

## What Changes

- One list of local models, with one verdict and one size from one function: Fast, Balanced and Smart first, in words, then every other model folded. Tokens per second, and whether the number was measured or estimated, show with advanced options.
- A **Voice** section: dictation and reading aloud, then the advanced voice settings and dictation in other apps. It replaces decision B8. The language for dictation is a list of names.
- **Chat** holds the switches about chats: suggested actions, follow-ups, widgets, autocomplete, temporary chats and the note that AI can make mistakes.
- In Connections, a connection not set up yet is one row with "Set up". Podman and Docker show when something needs them, or with advanced options. Email opens on Gmail.
- A link to a setting opens it wherever it is, and a test compares the settings of before with those of now: none gone, none harder to reach, each found by its old words in English and Portuguese.

Out of scope, waiting for `automatic-scope`: Privacy & permissions, and the words of "Changes in chats". Next: updates and version, this month's spending, deleting every chat, and a fold for specialists.

## Capabilities

### Modified Capabilities
- `settings/levels`: six basic sections; the local model list; nothing is lost when settings move.
- `settings/schema`: the sections the dialog lists; the count of basic settings.
- `models/local-device`: one judge for the profiles and the catalogue; estimate and measurement.
- `connections/center`: a connection not set up is one row.
- `connections/containers`: when the engine's card shows.
- `connections/email-setup`: a new setup opens on Gmail.

## Impact

`src-tauri/src/settings/schema*`, `chat/models/local_models/{device,fit}.rs`, `chat/multimedia/media.rs`, one new command (`chat_set_voice_models`), `webview/pages/app/settings`, `pages/connections`, `pages/email-setup.ts`, five translations. No stored value changes and nothing is migrated. No difference between Linux, macOS and Windows beyond the hardware each reports.
