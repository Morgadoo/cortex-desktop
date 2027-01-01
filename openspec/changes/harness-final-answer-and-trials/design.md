# Design

## The last answer

**What counts as a written call.** The marks a model writes calls with, followed by what a call has after them (a name and `{`), anywhere in the answer. Text in a code block, between backticks or in quotation marks is an example and does not count. Neither does an answer to a person whose message speaks of such calls. In 2,540 saved replies only the three lost ones have such a mark.

**Asking once more.** The written reply is taken back from the chat. While tools are offered, the turn goes on with a note, and the model may make the call. On the last request, the same request goes out again with a note after it, beside the chat, as other questions of the engine do. Measured on the three saved conversations: the same request alone gave a written call 9 times in 9, and with the note a readable answer 9 times in 9. Sending the tools with `tool_choice` set to none also gave 9 in 9, but not every service takes it.

**When it fails again.** The turn ends with one sentence of the app's own that says what was saved and that the summary is missing, followed by the last answer the model gave in that turn, if there is one. The turn still counts as unverified.

It counts towards the turn's limits, and Stop ends it. Nothing is sent where the money of the turn is spent.

## Trials

**The mouse.** A click and a press send the button down, wait at least a tenth of a second, and let go on what is there then. The click goes to the element that holds both places, as browsers do. When the first element is gone there is no click, and the step says so.

**The keyboard.** Text goes one letter at a time to the field that has the focus, with its key events. When the focus is lost on the way the step fails and says after which letters. The first forty letters have a pause between them, the rest follow at once, so that a long text stays within the time of a step. Dates, colours and sliders are not written by hand in letters and are still set whole.

**Code.** `run` may click or set values. The report names those steps in one line. It is read from the code: a call to `click` or `dispatchEvent`, or an assignment to something the code itself did not declare. A function of the app's that changes its state is not recognised.

## Packages

The interpreter is asked once which of six packages it finds, without the person's own folder, which a run does not see. The sentence takes the place of the advice to use matplotlib where it is not there.

## Edits

The closest passage is found as the file tool finds it. A call without an `id` means the only canvas of the chat, and one that tries an app the only app. Creating a canvas needs content, so it is never taken for a change.

## Approval and isolation

Nothing new runs, reads or leaves the computer, except the one more request to the same model, which is recorded like the others.
