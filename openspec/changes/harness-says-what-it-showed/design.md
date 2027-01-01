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

## Approval and isolation

Nothing new runs, reads or leaves the computer. The added replies count towards the turn's limits, and Stop ends them.
