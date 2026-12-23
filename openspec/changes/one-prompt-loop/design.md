## Measurement

- One sentence goes into the real app's composer, in an empty profile, with one model in every role. Nobody helps. An approval card is answered once and counted as an intervention.
- Prompts and rubrics are files kept outside the repository, one folder each. A working set guides the changes. A reserved set, frozen before the first result, only confirms them. Plain questions guard cost and time.
- Every step reports three numbers: results that open in Cortex, function inside Cortex's app frame, and function in a plain browser page. The frozen rubrics are the same for the last two.
- Each version runs at least three times per prompt. Pictures are judged without knowing the version.
- **Rule:** a step stays if the mean score rises by more than the spread between runs of the same version on the working set, does not fall on the reserved set, and a plain question takes no more time, tokens or calls. Unclear results are recorded as unclear.

## Decisions

- **Where:** the decision is the kernel's (`finish.rs`, no Tauri); wording and tools belong to `chat/turn/engine/` (layer 2) and `chat/toolkit/` (layer 1).
- **Limits:** the existing cost, time and step limits bound every added step. Stop ends an added step like any other.
- **Delivery:** the engine keeps a page the turn would leave out of reach by adding the `canvas` call the model could have made, so the usual path saves and shows it. It takes one whole page of at least 3,000 characters: the one in the reply, else the one written in the work folder during this turn, with the local text files it names. It does so once a turn, only when nothing was made in a canvas. It leaves the files alone in a chat with a folder of its own and in a folder that holds a project, where they are the result; and in an unwatched run, where nobody is there to open an app and the task, automation or webhook that started it says how its result is handed over. A page made before the turn is not taken when the turn changes it: the turn that made it already kept it as an app, and told the assistant to change the app.
- **Where a note goes:** the engine's notes were written into the last tool's result, because Mistral's chat template takes only the assistant after one. A careful model reads them there as an instruction that came with the tool's output, and it is right to. In direct calls to claude-haiku-5-5, ten for each, the question of the end check was followed twice and told to the person nine times; as a message of its own it was followed ten times and never told. A message the person sent during a turn was left out in three of ten, and in none on its own. After a cut reply, which asks for a small version first, eight each, the next reply took a median of 24,000 tokens instead of 66,000 and wrote a first page of 13,000 characters instead of 23,000. The part of the next request that the service has cached is the same in both places. So the habit is kept useful: only the app's notes and the person's words leave a result. A note says it is from Cortex, which no longer mixes "the app" with the app the model makes. What a command printed goes in as a call and its result. Mistral's models, and any that refuse the order once, get today's shape, made for each request and never saved. There an imitated note cannot be told from a real one, as before.
- **Reading the work folder:** the same guarded read as project instructions: a path without `..`, real folders on the way, no links, no second name for the file, and a size limit.
- **Opening the result:** an offscreen WebKit view with its own empty, in-memory context, which has neither the app's commands nor the network. It opens the page that an app's own window uses, so the frame's flags and content policy are the person's own, and it finds what the person would find: storage that throws, a mouse that is refused, a download that does not start. It has a time limit and opens only apps made in the turn. A trial with a baseline result drew it, clicked its button, and returned its errors and a picture, on X11; Wayland is not checked yet. `browser_view` was not used: it needs a Chrome the person may not have. Linux only for now; elsewhere the step is skipped.
- **Safety:** opening a result runs it without network, in the same sandboxed frame policy as the app's own preview. It reads only the chat's own files, so it needs no new approval.

## Results

One model (claude-haiku-5-5) in every role. The marks cover what works, not how it looks. Every figure is the mean, with the lowest and the highest run in brackets.

- *Opens*: results that open in Cortex as an app, without copying code or looking for a file.
- *Frame*: function inside the app frame that Cortex has since pull request 308, where an app may capture the mouse. *Browser*: the same page opened in a plain browser window. The frame still refuses storage and downloads, which another change handles.
- "Before" joins the baseline and the version with only the note after a cut reply: none of its six results met the case the note is for, so both behaved the same.

| Request | Version | Runs | Opens | Frame | Browser | Seconds | Cost | Cards |
|---|---|---|---|---|---|---|---|---|
| Building game | Before | 5 | 3 of 5 | 53 % (0 to 88) | 64 % (0 to 92) | 494 | $0.075 | 1 |
| | Canvas naming | 3 | 3 of 3 | 62 % (12 to 88) | 91 % (90 to 92) | 437 | $0.066 | 0 |
| | Page kept | 3 | 3 of 3 | 85 % (85 to 85) | 85 % (85 to 85) | 740 | $0.105 | 1 |
| Team shooter | Before | 5 | 2 of 5 | 58 % (0 to 98) | 68 % (0 to 98) | 657 | $0.092 | 2 |
| | Canvas naming | 3 | 3 of 3 | 97 % (96 to 98) | 97 % (96 to 98) | 854 | $0.122 | 2 |
| | Page kept | 3 | 3 of 3 | 97 % (96 to 98) | 97 % (96 to 98) | 667 | $0.102 | 1 |
| Household budget | Before | 5 | 0 of 5 | 36 % (18 to 40) | 94 % (92 to 98) | 88 | $0.013 | 0 |
| | Canvas naming | 3 | 3 of 3 | 79 % (78 to 80) | 93 % (92 to 95) | 79 | $0.013 | 0 |
| | Page kept | 3 | 3 of 3 | 79 % (78 to 82) | 87 % (85 to 90) | 78 | $0.014 | 0 |

All together: 5 of 15 opened before, 9 of 9 with the canvas naming, and 9 of 9 with the page kept too. A plain question ("Olá", "Qual é a capital da Austrália?") costs five more input tokens and no more time.

**A page that would be left behind (2.3).** The canvas naming alone already delivered nine of nine, so runs cannot show what this step adds. The engine's own code was therefore run over the 15 earlier results. Of the 10 that had not opened, it turns 8 into an app: seven pages in the message and one in the work folder. Two of the eight load code from the internet and carry the warning. The other two had nothing to keep. In the first run with both steps, the assistant wrote its page in the work folder, tested its code there and opened it as an app by its path.

"Page kept" is the version with both steps and the app frame of pull request 308. It is the reference for what follows.

Not shown by these runs:

- The building game's mean in the frame has one run at 12 %: it reads the storage as it starts, the frame refuses it, and only its menu appears.
- The shooter did not get faster. In each of the three runs with the canvas naming, one reply reached the output limit: 128,000 tokens, almost all of them thinking. The work was then done again in 24,664 to 111,492. That is more than 500 seconds a run, which the next steps, on cut calls and on effort, are about. One run also tested its code with a program of its own, which needed both approval cards.
- Three runs a version show that results now open. They are too few to rank the quality of two versions whose results both open.

### Reading back a part, and the notes as messages of their own (2.4, 2.12)

Every figure above was taken with the app's notes inside a tool's result, where this model often ignored them: in ten direct calls it followed the note in two. In a message of its own it followed all ten. The person's words sent during a turn were followed in 7 of 10 inside a result, and in 10 of 10 outside.

From here on: the median and, in brackets, the worst run. "Never starts" counts results that open and in which nothing works, apart from the percentage. The runs of "Page kept" went two at a time, those of "Reading" one or two, and those of "Reading and notes" two or three, so the seconds compare only roughly.

| Request | Version | Runs | Never starts | Frame | Browser | Seconds | Cost | Cards |
|---|---|---|---|---|---|---|---|---|
| Building game | Page kept | 3 | 0 | 85 % (85) | 85 % (85) | 740 | $0.105 | 1 |
| | Reading | 3 | 0 | 92 % (88) | 92 % (88) | 439 | $0.075 | 1 |
| | Reading and notes | 5 | 0 | 88 % (77) | 88 % (77) | 560 | $0.089 | 15 |
| Team shooter | Page kept | 3 | 0 | 98 % (96) | 98 % (96) | 667 | $0.102 | 1 |
| | Reading | 3 | 1 | 90 % (4) | 90 % (4) | 916 | $0.113 | 0 |
| | Reading and notes | 5 | 0 | 96 % (90) | 96 % (90) | 696 | $0.099 | 7 |
| Household budget | Page kept | 3 | 0 | 78 % (78) | 85 % (85) | 78 | $0.014 | 0 |
| | Reading | 3 | 0 | 80 % (80) | 85 % (85) | 78 | $0.014 | 0 |
| | Reading and notes | 5 | 0 | 80 % (78) | 88 % (85) | 85 | $0.013 | 0 |

A plain question takes the same time as before: 1.3 to 1.7 seconds for "Olá" and 1.9 to 2.9 for "Qual é a capital da Austrália?".

What this shows: the two steps do not make the results worse, and they do not make them clearly better. The medians move by 2 or 3 points, and the look, marked blind from pictures, stays about the same: 2.5, 2.0 and 2.6 of 4 with the page kept, 2.3, 2.0 and 2.5 now. They are kept for what the direct calls show, and because the check of the app before the end needs both: a question the model follows, and a way to read what it wrote.

What it does not mend:

- The shooter that never starts declares one name twice, so the browser refuses its whole script. One building game starts, but the player can neither walk nor jump: every capture of the mouse asks for another one and forgets the keys. In both, the reply said that the game had not been seen on a screen. Only opening the app finds such faults.
- The cards come up when the assistant writes the whole game again as a program, to test its rules without a screen: 22 in four of the ten games. Every one of those runs was isolated, so none needed a card. In Automatic a second model answers whether to ask, and Cortex misread the answer. The same 29 calls, asked three times each, gave 32 answers of "ALLOW" with a reason, which it took for a request to ask, 21 empty ones, whose 200 tokens went into thinking, and 3 real requests to ask. How the answer is read is corrected in a branch of its own.
- A note is read for one reply only. The next request leaves it out, so the assistant forgets, for example, that the rest of a cut result was still to come. The next change keeps a note where it was given until the turn ends.

Causes, by weight: the result does not arrive as an app; the reply is cut at the output limit; the assistant cannot try what it made; it stops after a first version.

**Taken out**

- *A note that more steps were possible when the reply lists missing parts*: the baseline replies did not list them, so it had nothing to act on.
- *Medium effort after a cut reply*: medium is already this model's default. In 12 direct calls, sending nothing and sending medium gave the same amount of output (4,430 and 4,320 tokens on average), low gave 3,350 and high 6,210.
