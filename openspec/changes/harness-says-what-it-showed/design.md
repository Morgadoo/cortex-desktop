# Design

## Steps

`steps_of` reads the list before anything opens, so the split and the refusal are there and the trial itself does not change. The window splits the steps the same way, because it pairs each with its line of the report. Empty fields (`null`) are left out first: some models fill in every field.

## What the app saved

The stand-in for `localStorage` already sends each save to the page around the app. The trial keeps the last one in memory for as long as that opening lasts, and serves it when the app's page is asked for again. Nothing is written, and the next trial starts with nothing.

## Effort

The catalog that comes with the app lists the levels of each model. The nearest one is asked for, the lower of two as near. A model that takes a budget or nothing is asked for nothing. Where the catalog does not know, the request goes as before. There is no list of names.

## The open fault

An error, a page that stopped answering and a blank page count, read from the report of the last trial. A step that failed does not: most of those are faults of the trial. A new version clears it. The model is told once in a turn, in the words of the report, and has the three replies and three minutes that the end of the check already gives. It is told when the check would end, and also when it answers before that.

Of eight saved reports of an app that stopped answering, three came only from steps that waited longer than a trial lasts. Such a report would send a sound app back to work, so it says now what ended the trial, and is no fault.

Replayed outside the app on the saved chat that ended with the freeze: 6 of 6 replies mended its cause. Of 265 saved chats with trials, two ended on a report with a fault and changed nothing after it. One was this freeze. The other was a trial that had only waited too long.

## A click on a text that is written again

WebKit gives no click when the piece of text under the pointer is replaced while the button is down, even where the element stays. A trial clicks by code and looked only at the element, so it called such a click done. It now also looks at the text, and only where the pointer is on its lines, because beside them the click is given. What the press itself changed is read before the pause in which the app may draw.

Compared with real pointer events on saved apps, ten clicks each: on 22 buttons that lose clicks it reported 159 of the 170 that were lost, and on 28 that work none of 280. The 11 it missed are on two buttons of one app, for a cause not found.

Measured on saved apps and not built: real pointer events, which found hardly more than an earlier form of this check (170 and 167 lost clicks) for more code, some of it `unsafe`; and pictures before and during a step, which showed swapped steering in 2 of 13 tries and called the right steering of another app reversed as often, for up to 2,600 tokens a step. A picture of the printed page drew complaints about nearly every app, right or faulty. Counting the cells of each table row in print found both faulty apps and accused none of nine others, but it sees only tables, and 21 of 354 saved chats with an app print at all.

Known limits, which were there before:

- An app that draws the button anew right after the press (0 ms) is taken for one that answered the press, so the step says done although nothing heard the click. The test draws it after 30 ms, which is what it is about.
- An app that acts on the press and draws the button anew in the next frame is told that the click was lost, although it did its work.

## Approval and isolation

Nothing new runs, reads or leaves the computer. The added replies count towards the turn's limits, and Stop ends them.
