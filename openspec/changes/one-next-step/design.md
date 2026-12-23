## Decisions

- **One function gives a task's buttons.** `taskButtons` answers with the main action for the state (start, review, clean up or open) and a "…" menu. Two lists of buttons had already grown apart.
- **The control says the state.** A button "Set up" says that a connection is not ready, and a switch that is on says that it works. The badge stays only for "Sign-in needed", which no control says.
- **Words before names.** The names after `/` stay as they are, because people who know them type them. They are the second line. A search matches the start of the name, or of a word in the line on screen from three letters on.
- **A menu goes where it fits.** `popoverSide` keeps the side asked for when the menu fits there, and otherwise takes the side with more room. Before, a menu opened above was moved down until it fitted, over the control that opened it.
- **Setup keeps one server of this kind.** The question stays, because saving loses the previous address and key. It now looks like the other choices of the setup and names the address that goes.
- **A folded version is the same card.** The chat already decides which card runs and sizes the others in one place (`live-app.ts`), so the row is a class on the card and not a second drawing. Two different apps are never folded, because each is the newest of its own.

## Trade-offs

Archiving or seeing the changes of a task on the board takes one more press. Both are also on the task's own page. The code, the link and the download of an earlier version of an app are there once it runs, and in the app's history.

No command, file access or model action is added, so there is nothing new to approve or sandbox. The change stays in the interface layer.
