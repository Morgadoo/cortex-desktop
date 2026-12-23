## Decisions

- **The reply's own words decide, not the person's.** Whether a message asks for a change is hard to tell in six languages. Whether a reply says "I changed", "corrigi" or "done" is easier, and it is the case the second question exists for: a model that only says it did the work. `cortex-kernel::claims` looks for a verb of doing in the first person and in the past, clause by clause, and leaves out negations, code and quotations. It asks once at most.
- **A miss costs less than a false alarm.** A claim that is not recognised leaves one answer, which the person reads. A false alarm gives two answers to one question, the fault that this change repairs. The list of verbs is short for that reason.
- **Runs nobody watches keep the old rule.** There the second question costs no reading, and an empty run is the worse result. The sentence "No change needed:" stays in their instructions only.
- **Work outside the folder is work.** A canvas, a picture or a write in a connected service ends the search for changed files, as a declined action already did.
- **The app's messages are recognised by one constant.** `cortex-store` owns the first words of the check, the engine writes it from there, and the transcript turns it into a note. The outline, the pinned question, the shared page and the export all read that transcript, so none needs a rule of its own.
- **A thought that was cut is kept beside the messages.** A service may refuse a thought it did not finish, so no request carries it. It is stored by position, like the times and the ratings, and follows the same edits, copies and deletions.
- **A search that fails is one line.** The model is told to say in one sentence that it could not search, and that the app offers the setting. The red card repeated the answer. The line keeps the next step. Links in an answer that read nothing are not listed as sources.
- **A missing connection is named only when no service was reached.** One refusal, or a page about something else, means that there is a connection.
- **Names are made in one place.** `core/models.ts` gives the name for every screen. The id shows under the name in the full list only where the name was made from its last part, because a gateway may have two that end alike.
- **A marked artifact can always be unmarked.** Without advanced options the classification still shows when it is not `internal`. Otherwise a person could not undo what a chat or a setting had marked.

## Trade-offs

A model that says "I fixed it" in words that are not on the list, or in another language, is believed, as in a chat outside Code. The Changes panel of the task shows that nothing changed.

Nothing in this change gives the model a new action, file or address, so the approval and sandbox rules stay as they are. The checks on claims and names are pure functions in the lowest crate that needs them.
