# Tasks: today-home

## 1. Plan

- [x] 1.1 Research (design "Research"), proposal, design, specs, tasks; plan row R6.22; `openspec validate today-home --strict`

## 2. Backend: calendars without the network

- [x] 2.1 `grounding/calendar/copies.rs`: keep a link's copy on every read, drop it when its calendar goes, today's events from files and copies only (D6)
- [x] 2.2 `calendar_events` and saving in Ligações keep the copy; commands `chat_calendar_today` and `chat_calendar_refresh`; `generate-commands.py`
- [x] 2.3 Tests: no calendar; a file read in place with titles only; a link shown only from its copy; removing a calendar drops its copy
- [x] 2.4 Setting `home-sections` in `settings/schema.rs` (Appearance, advanced, group) (D7)

## 3. The model

- [x] 3.1 `pages/today-model.ts`: sections, order, caps, empty states, fresh start, simple/advanced, hidden sections, the two local reads (D2–D5, D9, D10)
- [x] 3.2 Tests: sections from fixtures (fresh, busy, chats only); simple vs advanced; hidden sections; empty states; waiting for reads; calendar order; confidential project chat; the reads call only the two local commands and never `fetch`

## 4. The screen

- [x] 4.1 `pages/today.ts` (rows reuse the Activity page's action button) and `chat/home-view.ts` (date line, the panel in place of the suggestions)
- [x] 4.2 `settings/home.ts` (the three switches), `core/prefs.ts`, `settings/cards.ts`
- [x] 4.3 `styles/app/pages/today.css` on tokens only
- [x] 4.4 Strings in pt (tu), es, fr, de, ar; `npm run check:i18n`

## 5. Verify

- [x] 5.1 App check on its own Xvfb, fresh HOME, private dbus, mock keyring, claude-haiku-5-5: empty state, then a project, an agent with a scheduled run, a pending approval and a reminder; light and dark, pt and one other language; stop everything by pid
- [x] 5.2 CONTRIBUTING "Before you push", `generate-types.sh --check` (LC_ALL=C), `openspec validate today-home --strict`
