## 1. Measure

- [x] 1.1 Runner, player and frozen prompts, outside the repository
- [x] 1.2 Baseline: three runs per working prompt, and the plain questions
- [x] 1.3 Rank the causes from the transcripts and set the order of group 2

## 2. Engine, one step at a time, each measured by the rule in the design

- [x] 2.1 Finish a reply cut at the output limit, in smaller parts, also when the cut falls inside a tool call, with turn tests
- [x] 2.2 Say what `canvas` is for, and offer it to whoever looks for a way to write files
- [x] 2.3 Keep a page left in the reply or in the work folder as an app, with tests of what is read and what is not; say on its card when it needs the internet
- [x] 2.4 Read back a part of a canvas, and say in the prompt when a canvas is shown in part
- [ ] 2.5 Compare low and medium effort with the high effort the app sends today
- [x] 2.6 Open, look at and use the result, name the main gaps against the request and go on, and never leave a version that opens worse than an earlier one, with tests of the sandbox
- [ ] 2.10 Build in three.js, and compare the same version with and without a sentence that says it exists; take it out if it only adds size
- [ ] 2.7 The visible list of what "done" means, with tests that a plain question gets none
- [x] 2.8 A word to the person when a cut turn stops. The progress while a long file is written came with the change `calm-long-runs`
- [x] 2.12 The app's notes and the person's messages during a turn as messages of their own, with tests of an imitated note and of the strict order
- [x] 2.13 Make the calls of a step that work on the same files in their order, with turn tests
- [x] 2.14 Check with a program what an answer states, and correct only the words the evidence shows to be wrong, with turn tests, measured on requests of many kinds and on plain questions
- [x] 2.15 Fold what a reply said before the engine had the turn go on, once an answer follows it, with tests of what stays as text
- [x] 2.16 Say what does not fit the card of the chat, where the person first has the app, with a test on a real page, measured on finished apps
- [ ] 2.9 The setting for how far to insist

## 3. Close

- [ ] 3.1 Translate the new strings into the five languages
- [ ] 3.2 Confirm on the reserved set and record the results in the design and in `docs/medir-o-agente.md`
- [ ] 3.3 Run the checks listed in CONTRIBUTING.md under "Before you push"
