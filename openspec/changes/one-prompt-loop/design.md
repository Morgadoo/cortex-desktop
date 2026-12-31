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
- **Opening the result:** an offscreen WebKit view with its own empty, in-memory context, which has neither the app's commands nor the network. It opens the page that an app's own window uses, so the frame's flags and content policy are the person's own, and it finds what the person would find. Each opening starts with nothing saved: the app gets the usual stand-in for `localStorage`, empty, and what it saves goes with the page. It has a time limit and opens only apps made in the turn. A trial with a baseline result drew it, clicked its button, and returned its errors and a picture, on X11; Wayland is not checked yet. `browser_view` was not used: it needs a Chrome the person may not have. Linux only for now; elsewhere the step is skipped.
- **A file the app gives:** the step that gave it says its name, its size and how it begins, so the model can read whether the right thing came out. No dialog opens and nothing is saved, because the page around the frame has no Cortex behind it there. The real frame asks where to save a file only right after the person did something, and takes up to 25 MB; a file offered as the app opens or while it only waits, or a larger one, is told as refused.
- **Nothing opens on the person's screen:** the view is out of sight, but what a page asks the system for is not. A page of house rules had a button to print it; the trial pressed it, the system's print dialog came up in front of the person, and the check stood still until somebody would close it. A trial answers every such dialog itself (print, choose a file or a colour, menus, notices) and tells the model what the person will be asked.
- **Using the result:** the model writes the steps, at most 30, because only it knows how its app is used and how its late states are reached. The page's own code answers them, so nothing of the person's system is clicked. The mouse capture is answered by a stand-in: a hidden window has no focus, and the person's pointer must never move. While the app has the mouse, a click on a button by its name fails and says why: the person has no pointer to click with. One measured game kept the mouse when the player died, and the button to go on could not be clicked; the trial had clicked it and called it good. A press of the mouse goes to the element that captured it, as in a real window, not to a mark drawn in the middle of the picture. Keys, presses and waits last at least three drawn frames: without the graphics card an app may draw twice a second, and a press of 0.15 seconds fell between two frames. Both had made models doubt things that work. One spent two of its five and a half minutes on a jump that worked, and told the person it might not. When the steps end with the mouse still captured, the report says that nobody has a pointer for the controls on the page. An app that asks for the mouse again from its own `pointerlockchange` does so without end, and one measured game cleared the held keys each time, so nobody could walk in it; the report counts those requests and says what they do. Some models write the list of steps as text; it is read as the list, because left out in silence the app was only opened and the model took its own clicks for dead. A longer list is made as far as it goes, and the report says how many steps were left: refused whole, as at first, it cost a reply each time, three in a row in one check. WebKit hides the text of errors inside the sandboxed frame, so when there was one the app is opened a second time without the frame, only to read it.
- **The mouse is somewhere.** Every press went to the middle of the page, also after a movement, so in a measured tower game the model could place one tower and gave up showing that the game can be won. The pointer now stays where a click or a movement left it, a press can name a point, and several keys can be held together. An app that captured the mouse still gets it in the middle, as before. The description also says that a state set by code was not shown to work for the person: in two measured games every room was "finished" that way, and in one of them the first step with a key threw the player against the wall.
- **A newer version while the person plays:** the card in the chat ran the newest version at once, which would end a game in progress each time the model mends something. A copy the person has used goes on until the reply is over or they press the button of the newer version's card. Before the person touches it, the newest version takes its place. The heading above the running copy says that Cortex is testing the app and that it can be used already, and later that a newer version is there, with a button for it: a person at the app does not see the rest of the chat. When the reply ends the chat draws it anew, and a copy in use stays where it was on the screen.
- **The question:** "What would the person who asked miss first?" It does not ask whether the app runs, which the look already says, and it names no kind of app.
- **How long the question lasts:** every request until the turn ends carries it, in the place where it was asked. Other notes are read once, because they speak of one moment. Sent once, the question was gone as soon as the model used a tool. It then took its first trial that went well for the end of the task, and ended with a list of things it had not tried. In 16 direct calls that repeated the same moment with the question still there, 14 went on to build what was missing, 2 tried the app again first, and none ended.
- **How many looks:** the model is shown the app once, to compare it with the request, and a second time only when it opens with an error after the changes. Every change is opened once out of sight, which costs seconds and no reply. The model's own trials count against the turn's steps, like any call.
- **When the check ends:** when the model answers and its last version opens without a new error. A model that goes on testing needs an end of its own, because the person waits and pays. After five minutes from the first look, or half of what the app had cost by then, whichever comes later, it is told to look for nothing more. A mend whose cause it has found may still be finished and tried once: one measured check was cut off with the cause in hand. Then it answers, naming what it knows to be left. Three replies or three minutes later, whichever comes first, it gets no more tools. Where the model costs nothing, half of the time counts in place of half of the cost. The turn's own limits still come first when they are shorter. A message the person sends during the check is new work and ends the count.
- **Never worse:** the engine remembers which version of the turn opened with the fewest errors. When the rounds are over and the last one opens with more, that version comes back as a new one, with a line in the chat. Another error in place of the first is no reason to go back, because one error can hide the next. What only the model's steps bring about is not counted: the steps differ from one trial to the next.
- **What the picture cannot say:** the view draws without the graphics card, so the report tells the model that how slow it is means nothing. Cortex's own line above the frame is hidden from the picture and the text.
- **What a trial must not get wrong:** the model believes the trial, so a false fault costs a repair of something that works. The chart libraries the frame offers are served there too. A key can be held for eight seconds, because a real app may ask for a long hold. Each step says which words came onto the page while it ran, because a picture taken at the end shows only the end. Without new words it says how much of the picture changed: a step may be made and do nothing. In three saved games a dead jump changed 0.25 % of the picture, and two that work 38 % and 42 %. The report ends by saying that the next trial starts from the opening, which models forgot.
- **While the person looks:** the card is there before the first look. A review of what changed makes sense for something the person had; for an app the same turn made, the panel keeps the running version and offers the newer one.
- **A question that goes on by itself (considered, not built):** in Automatic, a question the assistant asks holds the whole task until somebody answers. After some minutes it could go on with the choice it would recommend, and say so. For someone who asked for an app and left the room that is the better outcome. The risks decide the shape: a question about something that cannot be undone, that costs money or that leaves the device must always wait; the model does not decide which kind a question is, because it is the one that wants to go on; a choice made for the person must be shown as Cortex's and be easy to change afterwards; and a person who is typing an answer must never lose the race. The cheaper cure comes first: asking less, only for what the person alone knows. It is worth building if questions still hold tasks after that.
- **Held against the request (2.7).** The model compares its app with the request itself, and then its answer ended the turn, also when it said that a part was not made: one measured run handed over one room of the three asked for. The same model now reads only the request, the last three trials and the answer, in one call without the work. The wording was chosen on 14 saved runs, five readings each. With two lists, missing and untested, it called parts missing that were there in 4 of 65 readings of the other 13 runs. With a third list, for the conditions the request itself sets, the missing rooms were found in 5 of 5, and something was called missing in 0 of 65, or 1 of 65 with the wording that is built in. The same runs served to choose the wording, so new runs have to confirm it. Its reply is a line of the chat, not a list the person has to manage. The first new run showed a gap: a game of three rooms stopped with its rules tested and no app, listed the rest and asked whether to go on. Nothing was read, because there was no app. Its plan had open steps, so an open plan is now the second sign. The second one showed another: two readings had the missing rooms built, the third found that nobody had shown them finished, and the turn ended there. Played with keys, the first step threw the player against the wall. What was not shown is therefore tried once also after the last reading.
- **An answer checked with evidence (2.14).** What helped an app, to use it before it is handed over, had no counterpart for an answer in words. Measured with claude-haiku-5-5 on answers it had given: a sentence at the start of the chat that asks for self-questioning changed nothing in 18 runs. Reading the answer again found a wrong statement in 2 of 5, and questions answered by a program in 4 of 5. Letting the model write the whole answer again put 3 of 4 right and spoiled correct figures beside them (3.7 % became 3.8 %). So the model names exact words, what they become and the evidence, and the app looks the evidence up. The wording was frozen before errors were planted in five requests of other kinds (a loan, a trip, a menu, a contract summary, code), five runs each: all 25 planted errors were named and, with the rule that is built in, corrected, and none of the 20 runs on the four answers without an error changed one. It took 7 to 21 seconds. What a program cannot prove it does not improve.
- **Which answers.** Eight figures, or five lines of code in a language the sandbox runs. The measured greetings and facts had at most two figures. It needs a sandbox and a mode in which code runs without a card: a check must not ask the person anything. An answer to a picture is left alone, since what the picture shows cannot be looked up.
- **What counts as evidence.** The request, the messages before it, what the tools gave and what the programs printed. The answer itself never does. A number inside a program counts only for a correction of code, because a program that prints what the model believes proves nothing else. A quote needs 16 characters in a row that were seen: models join two pieces with dots. The limit is known: a program can be wrong too, so the evidence shows where a correction comes from, not that it is true.
- **Safety:** opening a result runs it without network, in the same sandboxed frame policy as the app's own preview. It reads only the chat's own files, so it needs no new approval.
- **A 3D library (2.10).** An app that draws in 3D writes its own engine, and that is a large part of its code. Three of the 15 first runs reached for three.js, always 0.160.0, as a module behind an import map: two built on it and could not open, and one gave the idea up. That release is the one built in, 649 KiB, or 166 KiB compressed, under the MIT licence. An app's frame has an opaque origin and cannot fetch a module, so the copy is a classic script and, when the page is served, its imports become names for what the script sets. The frame's policy does not change and neither does the stored source. The add-ons are left out until a run asks for one. It stays only if telling the model about it saves tokens, time or cut replies without losing function.

## Results

One model (claude-haiku-5-5) in every role. The marks cover what works, not how it looks. Every figure is the mean, with the lowest and the highest run in brackets.

- *Opens*: results that open in Cortex as an app, without copying code or looking for a file.
- *Frame*: function inside the app frame that Cortex has since pull request 308, where an app may capture the mouse. *Browser*: the same page opened in a plain browser window. The frame then refused storage and downloads; the change `app-storage` has since given it both.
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

### Opening and using the app before the end (2.6)

The percentages stopped telling the versions apart: with a median of 87 % and 98 %, four of ten games still had a fault a person meets in the first minutes. The faults are therefore counted by themselves. A program plays every game as the person does, with a real keyboard and mouse: it walks, jumps, breaks and places, opens the panel, pauses, dies, buys, shoots and lets a round end. What it blames was looked at by hand once.

Ten games more do not show either whether a check is better, because each run makes a new game with faults of its own. So the check was measured on first versions that stay the same: seven saved games with one known fault each, and one with none. The model's first answer is replayed, and only the check runs. Three runs of each case:

| Known fault of the first version | First check | The trial says more (kept) | And a longer question |
|---|---|---|---|
| One name declared twice, so nothing starts | 3 of 3 | 3 of 3 | 3 of 3 |
| After the player dies, no button can be clicked | 2 of 3 | 3 of 3 | 2 of 3 |
| The player cannot walk | 1 of 3 | 3 of 3 | 3 of 3 |
| The jump does nothing | 0 of 3 | 3 of 3 | 1 of 3 |
| The player's own head covers the view | 2 of 3 | 2 of 3 | 1 of 3 |
| The other players stand still | 1 of 3 | 0 of 3 | 0 of 3 |
| The clock goes on in the pause | 0 of 3 | 0 of 3 | 0 of 3 |
| **Mended** | **9 of 21** | **14 of 21** | **10 of 21** |
| The game without a fault, untouched | 3 of 3 | 3 of 3 | 3 of 3 |
| Results with a fault the first version did not have | 0 | 0 | 1 |
| Mean time and cost of the whole check | 257 s, $0.064 | 245 s, $0.062 | 268 s, $0.064 |

What was added between the first two columns is in the trial's report, not in the question: how much of the picture each step changed, how often the app asked for the mouse while it had it, and that every trial starts anew. The dead jump was found after 3.4 minutes through "the picture hardly changed (0.80 %)", and after the mend the same step changed 38 %. The game nobody could walk in was found after 1.7 minutes through "The app asked for the mouse 656 times more while it had it", where the first check needed 5.2 minutes or did not find it.

The longer question asked, besides, to read twice what should stand still while the app is stopped, to say what a stranger sees in the last picture, and to take parts out until a fault goes. It found less, and it is taken out. The steps went to what it added, and the controls got fewer of them.

What the check does not find:

- **Something that goes on when it should have stopped, or stands still when it should move.** One of 18 checks mended it. The model seldom brings the state about: one of the nine checks of the game with the clock pressed Esc, the round then ran out of time in the pause, and the model did not take it for a fault. Where it looks for movement, it looks once: it told the person that the other players walk after five of nine had taken a first step, and they stopped soon after. A sentence did not cure this. The next attempt belongs in the trial, which could name the keys and controls of the app that no step has used yet.
- **A view that is covered.** There is no general sign for it. In 18 games, neither the share of one colour nor the share of the picture that never changes tells the covered view from a good one: two good games kept the same picture at all their points. The model sees it in the picture, or not.

- **An open panel, and a second game with the clock in the pause.** Two more cases were kept aside, and no wording was written after a look at them. In the first the mouse does not come back to the game when a panel closes, in the second the match goes on in the pause. The check mended neither, in three runs each. In one run of the second it mended another fault, a button at the end that nobody could click while the mouse was held.

**Coming back and dying again: a wording tried and dropped.** One of the new building games below puts the player back so high that the fall kills them again, each time. Its own check never let the player die. To see such a fault, a check has to end or lose what can end, go on the way the app offers, and read the state again some seconds later, not at once. The question was changed to say exactly that, in general words, and both wordings ran five times on this first version:

| Wording | Mended | Mean time and cost |
|---|---|---|
| "Where the app has an end, bring it about" (kept) | 4 of 5 | 275 s, $0.065 |
| "Where something can end or be lost, bring that about, go on the way the app offers, and some seconds later read whether everything works again" | 2 of 5 | 251 s, $0.063 |

The new wording is not in the code. Four of the older cases ran once with it before it was stopped, because it lost on the one it was written for: the dead menu, the missing walk and the dead jump were mended, and the game without a fault stayed untouched, as with the kept one. Five runs do not show that it is worse, only that it does not help. With each wording, four of five checks let the player die, so the sentence did not change that. The other check of each never tried. Of the eight that did, two failed, both with the new wording: they saw the death screen again, took it for a button that does not answer, called the way back from the app's own code and read the state in the same instant, when it was still right. The six that found the cause read it again later. The next attempt therefore belongs in the trial, which could say by itself that a step brought back what the step before it had taken away.

**The whole request, with the check.** Three new runs of each prompt, two or three at a time, with the wording kept:

| Request | Frame, median (worst) | Reading and notes, before | Seconds | Cost |
|---|---|---|---|---|
| Building game | 94 % (90) | 88 % (77) | 904 | $0.117 |
| Team shooter | 94 % (92) | 96 % (90) | 854 | $0.113 |
| Household budget | 98 % (92) | 80 % (78) | 191 | $0.027 |

All nine open and start, and none asked for approval. Seven of the nine have no fault in their function that the playing program or a look by hand finds; two of the budgets are wider than a telephone. One building game has the fault above. One shooter lacks a real pause: Esc frees the mouse and the match goes on. A page for lent books, asked three times, also works in all three: it adds, keeps after a reload, corrects and marks as returned, in 122 to 160 seconds for $0.014 to $0.018. "Olá" takes 1.3 to 1.4 seconds and "Qual é a capital da Austrália?" 1.8 to 2.2, as before.

The gain in points is probable for the building game and clear for the budget, but there not all of it is the check's: since the earlier runs an app can keep its data in the frame. In a browser, where it always could, the budget went from 88 % to 98 %. For the shooter there is none, and the check shows there in the faults, not in the points. The price is time: the check adds 1.2 to 6.2 minutes, and about as much again to the cost of a small app.

Causes, by weight: the result does not arrive as an app; the reply is cut at the output limit; the assistant cannot try what it made; it stops after a first version.

**Taken out**

- *A note that more steps were possible when the reply lists missing parts*: the baseline replies did not list them, so it had nothing to act on.
- *Medium effort after a cut reply*: taken out for a wrong reason, that medium is this model's default. It is when nothing is sent, but the app sends high in every request of a chat whose speed is "Think", which the requests it makes show. In 12 direct calls, sending nothing gave 4,430 tokens of output on average, low 3,350, medium 4,320 and high 6,210. Low and medium are therefore measured against today's high (task 2.5).
